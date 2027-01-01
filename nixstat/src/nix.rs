use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::data::{DiffEntry, DiffKind, Generation, PackageEntry, StoreSnapshot};

const PROFILES_DIR: &str = "/nix/var/nix/profiles";
const SYSTEM_PROFILE: &str = "/nix/var/nix/profiles/system";

pub enum ScanEvent {
    Progress(String),
    Finished(Result<StoreSnapshot, String>),
}

/// Scans all NixOS system generations, their closures, exact store path sizes, and overlap.
pub fn scan_system(labels: &BTreeMap<String, String>, tx: &Sender<ScanEvent>) -> Result<StoreSnapshot, String> {
    let _ = tx.send(ScanEvent::Progress("Reading /nix/var/nix/profiles...".into()));

    let current_link = fs::read_link(SYSTEM_PROFILE)
        .ok()
        .and_then(|p| p.file_name().map(|f| f.to_string_lossy().into_owned()));

    let current_store_path = fs::canonicalize(SYSTEM_PROFILE)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();

    let booted_store_path = fs::canonicalize("/run/current-system")
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();

    let mut raw_gens: Vec<(u32, String, String)> = Vec::new();
    let entries = fs::read_dir(PROFILES_DIR)
        .map_err(|e| format!("Failed to read {PROFILES_DIR}: {e}"))?;

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(rest) = name.strip_prefix("system-") else {
            continue;
        };
        let Some(num_str) = rest.strip_suffix("-link") else {
            continue;
        };
        let Ok(id) = num_str.parse::<u32>() else {
            continue;
        };
        let link_path = format!("{PROFILES_DIR}/{name}");
        let Ok(target) = fs::canonicalize(&link_path) else {
            continue;
        };
        raw_gens.push((id, link_path, target.to_string_lossy().into_owned()));
    }

    // Newest generation first
    raw_gens.sort_by_key(|b| std::cmp::Reverse(b.0));

    if raw_gens.is_empty() {
        return Ok(StoreSnapshot::empty());
    }

    // Deduplicate store-path closure queries (rollbacks like gen 57 -> gen 55 share the exact target).
    let mut path_to_id: HashMap<String, usize> = HashMap::new();
    let mut all_paths: Vec<String> = Vec::new();
    let mut closure_cache: HashMap<String, Vec<usize>> = HashMap::new();
    let mut desktop_cache: HashMap<String, String> = HashMap::new();

    let total_gens = raw_gens.len();
    let mut generations: Vec<Generation> = Vec::with_capacity(total_gens);

    for (idx, (id, link_path, store_path)) in raw_gens.into_iter().enumerate() {
        let _ = tx.send(ScanEvent::Progress(format!(
            "Querying closure for generation #{id} ({}/{total_gens})...",
            idx + 1
        )));

        let path_ids = if let Some(cached) = closure_cache.get(&store_path) {
            cached.clone()
        } else {
            let paths = query_closure(&store_path)?;
            let desktop = detect_desktop(&paths);
            let mut ids = Vec::with_capacity(paths.len());
            for p in paths {
                let pid = if let Some(&existing) = path_to_id.get(&p) {
                    existing
                } else {
                    let next = all_paths.len();
                    all_paths.push(p.clone());
                    path_to_id.insert(p, next);
                    next
                };
                ids.push(pid);
            }
            desktop_cache.insert(store_path.clone(), desktop);
            closure_cache.insert(store_path.clone(), ids.clone());
            ids
        };

        let created = symlink_mtime_string(&link_path);
        let nixos_version = read_nixos_version(&store_path);
        let host = parse_host_from_store_path(&store_path);
        let desktop = desktop_cache
            .get(&store_path)
            .cloned()
            .unwrap_or_else(|| "TTY / Other".into());

        let link_name = Path::new(&link_path)
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
        let is_profile_current = current_link.as_deref() == Some(link_name.as_str());
        let is_booted = !booted_store_path.is_empty() && store_path == booted_store_path;
        let label = labels.get(&store_path).cloned();

        generations.push(Generation {
            id,
            store_path,
            host,
            nixos_version,
            label,
            is_profile_current,
            is_booted,
            created,
            desktop,
            closure_bytes: 0,
            closure_paths: path_ids.len(),
            unique_bytes: 0,
            unique_paths: 0,
            overlap_with_current_pct: 0,
            path_ids,
            top_unique: Vec::new(),
        });
    }

    let _ = tx.send(ScanEvent::Progress(format!(
        "Sizing {} unique store paths...",
        all_paths.len()
    )));

    let sizes_map = query_path_sizes(&all_paths)?;
    let path_sizes: Vec<u64> = all_paths
        .iter()
        .map(|p| sizes_map.get(p).copied().unwrap_or(0))
        .collect();

    // Count references across all listed generations.
    let mut ref_counts = vec![0u32; all_paths.len()];
    for generation in &generations {
        for &pid in &generation.path_ids {
            ref_counts[pid] += 1;
        }
    }

    // Active generation set for overlap percentage (prefer booted, fallback to profile current).
    let active_set: HashSet<usize> = generations
        .iter()
        .find(|g| g.is_booted)
        .or_else(|| generations.iter().find(|g| g.is_profile_current))
        .map(|g| g.path_ids.iter().copied().collect())
        .unwrap_or_default();

    for generation in &mut generations {
        let mut closure_bytes = 0u64;
        let mut shared_with_active_bytes = 0u64;
        let mut unique_bytes = 0u64;
        let mut unique_paths = 0usize;
        let mut unique_pkgs: Vec<PackageEntry> = Vec::new();

        for &pid in &generation.path_ids {
            let sz = path_sizes[pid];
            closure_bytes += sz;
            if active_set.contains(&pid) {
                shared_with_active_bytes += sz;
            }
            if ref_counts[pid] == 1 {
                unique_bytes += sz;
                unique_paths += 1;
                unique_pkgs.push(PackageEntry {
                    name: strip_store_prefix(&all_paths[pid]),
                    size_bytes: sz,
                });
            }
        }

        unique_pkgs.sort_by_key(|b| std::cmp::Reverse(b.size_bytes));
        unique_pkgs.truncate(5);

        let overlap_pct = if closure_bytes > 0 {
            ((shared_with_active_bytes as f64 / closure_bytes as f64) * 100.0).round() as u8
        } else {
            0
        };

        generation.closure_bytes = closure_bytes;
        generation.unique_bytes = unique_bytes;
        generation.unique_paths = unique_paths;
        generation.overlap_with_current_pct = overlap_pct;
        generation.top_unique = unique_pkgs;
    }

    Ok(StoreSnapshot {
        generations,
        path_sizes,
        ref_counts,
        current_store_path,
        booted_store_path,
    })
}

fn query_closure(path: &str) -> Result<Vec<String>, String> {
    let output = Command::new("nix-store")
        .args(["-qR", path])
        .output()
        .map_err(|e| format!("Failed to run nix-store -qR: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "nix-store -qR failed for {path}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect())
}

fn query_path_sizes(paths: &[String]) -> Result<HashMap<String, u64>, String> {
    if paths.is_empty() {
        return Ok(HashMap::new());
    }

    let mut child = Command::new("nix")
        .args([
            "--extra-experimental-features",
            "nix-command",
            "path-info",
            "--stdin",
            "-s",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn nix path-info: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        for p in paths {
            let _ = writeln!(stdin, "{p}");
        }
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Failed waiting for nix path-info: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "nix path-info failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let mut map = HashMap::with_capacity(paths.len());
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let mut parts = line.split_whitespace();
        let (Some(path), Some(size_str)) = (parts.next(), parts.next()) else {
            continue;
        };
        if let Ok(sz) = size_str.parse::<u64>() {
            map.insert(path.to_owned(), sz);
        }
    }

    Ok(map)
}

/// Runs `nix store diff-closures <from> <to>` and parses readable package entries.
pub fn query_diff(from_path: &str, to_path: &str) -> Result<Vec<DiffEntry>, String> {
    let output = Command::new("nix")
        .args([
            "--extra-experimental-features",
            "nix-command",
            "store",
            "diff-closures",
            from_path,
            to_path,
        ])
        .output()
        .map_err(|e| format!("Failed to run nix store diff-closures: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "diff-closures failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let mut entries = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let kind = if trimmed.contains("∅ →") {
            DiffKind::Added
        } else if trimmed.contains("→ ∅") {
            DiffKind::Removed
        } else {
            DiffKind::Changed
        };
        entries.push(DiffEntry {
            kind,
            text: trimmed.to_owned(),
        });
    }

    if entries.is_empty() {
        entries.push(DiffEntry {
            kind: DiffKind::Changed,
            text: "(no closure differences)".into(),
        });
    }

    Ok(entries)
}

fn detect_desktop(paths: &[String]) -> String {
    let mut found = Vec::new();
    let has = |needle: &str| paths.iter().any(|p| p.contains(needle));
    if has("-gnome-shell-") {
        found.push("GNOME");
    }
    if has("-plasma-desktop-") {
        found.push("KDE Plasma");
    }
    if has("-hyprland-") {
        found.push("Hyprland");
    }
    if has("-sway-unwrapped-") {
        found.push("Sway");
    }
    if has("-xfce4-session-") {
        found.push("XFCE");
    }
    if found.is_empty() {
        "TTY / Other".into()
    } else {
        found.join(" + ")
    }
}

fn read_nixos_version(store_path: &str) -> String {
    fs::read_to_string(format!("{store_path}/nixos-version"))
        .map(|s| s.trim().to_owned())
        .unwrap_or_else(|_| "unknown".into())
}

fn parse_host_from_store_path(store_path: &str) -> String {
    let name = strip_store_prefix(store_path);
    if let Some(rest) = name.strip_prefix("nixos-system-")
        && let Some((host, _)) = rest.split_once("-2")
    {
        return host.to_owned();
    }
    "unknown".into()
}

fn strip_store_prefix(path: &str) -> String {
    let base = path.strip_prefix("/nix/store/").unwrap_or(path);
    if base.len() > 33 && base.as_bytes()[32] == b'-' {
        base[33..].to_owned()
    } else {
        base.to_owned()
    }
}

fn symlink_mtime_string(path: &str) -> String {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return "unknown".into();
    };
    let Ok(modified) = meta.modified() else {
        return "unknown".into();
    };
    format_utc_datetime(modified)
}

/// Formats SystemTime as `YYYY-MM-DD HH:MM UTC` using Howard Hinnant's civil-from-days algorithm.
fn format_utc_datetime(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let hour = tod / 3600;
    let minute = (tod % 3600) / 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };

    format!("{y:04}-{m:02}-{d:02} {hour:02}:{minute:02}Z")
}

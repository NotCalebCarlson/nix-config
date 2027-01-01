#[derive(Debug, Clone)]
pub struct PackageEntry {
    pub name: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    Added,
    Removed,
    Changed,
}

#[derive(Debug, Clone)]
pub struct DiffEntry {
    pub kind: DiffKind,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Generation {
    pub id: u32,
    pub store_path: String,
    pub host: String,
    pub nixos_version: String,
    pub label: Option<String>,
    pub is_profile_current: bool,
    pub is_booted: bool,
    pub created: String,
    pub desktop: String,
    pub closure_bytes: u64,
    pub closure_paths: usize,
    pub unique_bytes: u64,
    pub unique_paths: usize,
    pub overlap_with_current_pct: u8,
    /// Indices into `StoreSnapshot::paths` representing this generation's closure.
    pub path_ids: Vec<usize>,
    pub top_unique: Vec<PackageEntry>,
}

impl Generation {
    pub fn is_protected(&self) -> bool {
        self.is_profile_current || self.is_booted
    }

    pub fn display_label(&self) -> String {
        if let Some(lbl) = &self.label {
            lbl.clone()
        } else {
            format!("{} ({})", self.desktop_short(), self.host)
        }
    }

    pub fn desktop_short(&self) -> &str {
        if self.desktop.starts_with("GNOME") {
            "gnome"
        } else if self.desktop.starts_with("KDE") {
            "kde"
        } else if self.desktop.starts_with("Hyprland") {
            "hyprland"
        } else if self.desktop.starts_with("Sway") {
            "sway"
        } else {
            "other"
        }
    }
}

/// Complete snapshot of all system generations and their shared/unique store paths.
#[derive(Debug, Clone)]
pub struct StoreSnapshot {
    pub generations: Vec<Generation>,
    /// Index-aligned store path sizes (bytes).
    pub path_sizes: Vec<u64>,
    /// How many generations in `generations` reference each path index.
    pub ref_counts: Vec<u32>,
    pub current_store_path: String,
    pub booted_store_path: String,
}

impl StoreSnapshot {
    pub fn empty() -> Self {
        Self {
            generations: Vec::new(),
            path_sizes: Vec::new(),
            ref_counts: Vec::new(),
            current_store_path: String::new(),
            booted_store_path: String::new(),
        }
    }

    pub fn total_tracked_bytes(&self) -> u64 {
        self.path_sizes
            .iter()
            .zip(self.ref_counts.iter())
            .filter(|(_, rc)| **rc > 0)
            .map(|(sz, _)| *sz)
            .sum()
    }

    /// Computes exact overlap and reclaimable stats for the currently marked generation IDs.
    pub fn compute_overview(&self, marked_ids: &std::collections::BTreeSet<u32>) -> StoreOverview {
        let total_gens = self.generations.len() as u32;
        if total_gens == 0 {
            return StoreOverview::default();
        }

        // Count how many times each path is referenced by a MARKED generation.
        let mut marked_counts = vec![0u32; self.path_sizes.len()];
        for generation in &self.generations {
            if marked_ids.contains(&generation.id) {
                for &pid in &generation.path_ids {
                    marked_counts[pid] += 1;
                }
            }
        }

        // Find active/primary generation (prefer booted, fallback to profile current).
        let active_path_ids: Option<&[usize]> = self
            .generations
            .iter()
            .find(|g| g.is_booted)
            .or_else(|| self.generations.iter().find(|g| g.is_profile_current))
            .map(|g| g.path_ids.as_slice());

        let mut in_active = vec![false; self.path_sizes.len()];
        if let Some(ids) = active_path_ids {
            for &pid in ids {
                in_active[pid] = true;
            }
        }

        let mut total_bytes = 0u64;
        let mut shared_all_bytes = 0u64;
        let mut shared_some_bytes = 0u64;
        let mut unique_current_bytes = 0u64;
        let mut selected_reclaimable_bytes = 0u64;
        let mut selected_shared_kept_bytes = 0u64;
        let mut max_reclaimable_bytes = 0u64;

        for (pid, &size) in self.path_sizes.iter().enumerate() {
            let rc = self.ref_counts[pid];
            if rc == 0 {
                continue;
            }
            total_bytes += size;

            let mc = marked_counts[pid];
            let would_be_freed = mc > 0 && mc == rc;
            if would_be_freed {
                selected_reclaimable_bytes += size;
            } else if mc > 0 {
                selected_shared_kept_bytes += size;
            }

            if !in_active[pid] {
                max_reclaimable_bytes += size;
            }

            if rc == total_gens {
                shared_all_bytes += size;
            } else if rc >= 2 {
                shared_some_bytes += size;
            } else if in_active[pid] {
                unique_current_bytes += size;
            }
        }

        // Any path with rc == 1 that is NOT in active and NOT in marked is still tracked in other_unique.
        let other_unique_bytes = total_bytes
            .saturating_sub(shared_all_bytes)
            .saturating_sub(shared_some_bytes)
            .saturating_sub(unique_current_bytes)
            .saturating_sub(selected_reclaimable_bytes);

        StoreOverview {
            total_bytes,
            shared_all_bytes,
            shared_some_bytes,
            unique_current_bytes,
            selected_reclaimable_bytes,
            selected_shared_kept_bytes,
            other_unique_bytes,
            max_reclaimable_bytes,
            total_paths: self.ref_counts.iter().filter(|&&rc| rc > 0).count(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct StoreOverview {
    pub total_bytes: u64,
    pub shared_all_bytes: u64,
    pub shared_some_bytes: u64,
    pub unique_current_bytes: u64,
    pub selected_reclaimable_bytes: u64,
    pub selected_shared_kept_bytes: u64,
    pub other_unique_bytes: u64,
    pub max_reclaimable_bytes: u64,
    pub total_paths: usize,
}

pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.1} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.0} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

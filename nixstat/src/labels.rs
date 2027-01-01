use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// Returns ~/.local/share/nixstat/labels.json (or $XDG_DATA_HOME/nixstat/labels.json).
pub fn labels_path() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME")
        && !xdg.is_empty()
    {
        return Some(PathBuf::from(xdg).join("nixstat").join("labels.json"));
    }
    let home = std::env::var("HOME").ok()?;
    Some(
        PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("nixstat")
            .join("labels.json"),
    )
}

/// Loads local generation labels keyed by store path (e.g. "/nix/store/...-nixos-system-...").
pub fn load_labels() -> BTreeMap<String, String> {
    let Some(path) = labels_path() else {
        return BTreeMap::new();
    };
    let Ok(contents) = fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    serde_json::from_str(&contents).unwrap_or_default()
}

pub fn save_labels(labels: &BTreeMap<String, String>) -> Result<PathBuf, String> {
    let path = labels_path().ok_or_else(|| "Could not determine HOME or XDG_DATA_HOME.".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(labels).map_err(|e| format!("Failed to serialize labels: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
    Ok(path)
}

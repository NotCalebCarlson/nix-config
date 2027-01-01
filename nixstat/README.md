# nixstat

A DE-agnostic Rust (`ratatui`) TUI for inspecting real NixOS generations, exact `/nix/store` path overlap, local generation labels, package diffs, and safe cleanup.

Works identically on GNOME, KDE Plasma, Hyprland, or over SSH.

## Running

```bash
cd /etc/nixos/nixstat
nix-shell --run "cargo run --release"
```

## Features

- Scans `/nix/var/nix/profiles/system-*-link` in a background thread so the UI opens immediately.
- Computes exact closure sizes and reference counts using `nix-store -qR` and `nix path-info --stdin -s` (with `--extra-experimental-features nix-command`).
- Detects host name (`nixos-system-<host>-*`), NixOS version, and desktop environment (`GNOME`, `KDE Plasma`, `Hyprland`, `Sway`, `XFCE`) for every generation.
- Protects both the **currently booted** generation (`/run/current-system`) and the **active profile symlink** (`/nix/var/nix/profiles/system`).
- Live **Store Overlap** chart updates dynamically as you mark generations—computing exact bytes that would be freed only when every referencing generation is marked.
- Persists friendly labels locally in `~/.local/share/nixstat/labels.json` (never renames system profile symlinks).
- Runs destructive commands (`delete-generations` / `nix-collect-garbage`) only after confirmation via `sudo`, then refreshes automatically.

## Keybindings

| Key | Action |
| --- | --- |
| `↑` / `↓` or `j` / `k` | Move between generations (or scroll diff popup) |
| `Home` / `End` | Jump to newest / oldest generation |
| `Space` | Mark/unmark generation for deletion (protected gens cannot be marked) |
| `r` | Edit/clear local label in `~/.local/share/nixstat/labels.json` |
| `d` | Confirm and delete marked generations via `sudo` |
| `v` | View live `nix store diff-closures` against the active generation |
| `g` | Confirm and run `sudo nix-collect-garbage` |
| `R` | Rescan generations and store sizes |
| `Tab` | Switch pane focus (Generations / Details) |
| `q` / `Esc` / `Ctrl+C` | Close modal or quit |

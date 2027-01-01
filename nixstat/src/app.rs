use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::data::{DiffEntry, Generation, StoreOverview, StoreSnapshot, format_bytes};
use crate::labels::{load_labels, save_labels};
use crate::nix::{ScanEvent, query_diff, scan_system};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Generations,
    Details,
}

#[derive(Debug, Clone)]
pub enum Modal {
    None,
    Rename { input: String },
    ConfirmDelete,
    ConfirmGc,
    Diff {
        title: String,
        entries: Vec<DiffEntry>,
        scroll: usize,
    },
}

/// Privileged action to run outside the alternate screen, then refresh.
#[derive(Debug, Clone)]
pub enum PendingCommand {
    DeleteGenerations(Vec<u32>),
    GarbageCollect,
}

pub struct App {
    pub snapshot: StoreSnapshot,
    pub labels: BTreeMap<String, String>,
    pub cursor: usize,
    pub scroll: usize,
    pub marked: BTreeSet<u32>,
    pub focus: Focus,
    pub modal: Modal,
    pub status: String,
    pub is_loading: bool,
    pub should_quit: bool,
    pub pending_command: Option<PendingCommand>,
    scan_rx: Option<Receiver<ScanEvent>>,
}

impl App {
    pub fn new() -> Self {
        let labels = load_labels();
        let mut app = Self {
            snapshot: StoreSnapshot::empty(),
            labels,
            cursor: 0,
            scroll: 0,
            marked: BTreeSet::new(),
            focus: Focus::Generations,
            modal: Modal::None,
            status: "Starting scan...".into(),
            is_loading: false,
            should_quit: false,
            pending_command: None,
            scan_rx: None,
        };
        app.start_scan();
        app
    }

    pub fn start_scan(&mut self) {
        let (tx, rx) = mpsc::channel();
        let labels = self.labels.clone();
        self.scan_rx = Some(rx);
        self.is_loading = true;
        self.status = "Scanning /nix/var/nix/profiles...".into();

        thread::spawn(move || {
            let res = scan_system(&labels, &tx);
            let _ = tx.send(ScanEvent::Finished(res));
        });
    }

    pub fn poll_background(&mut self) {
        let mut finished = None;
        if let Some(rx) = &self.scan_rx {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    ScanEvent::Progress(msg) => self.status = msg,
                    ScanEvent::Finished(res) => {
                        finished = Some(res);
                        break;
                    }
                }
            }
        }

        if let Some(res) = finished {
            self.scan_rx = None;
            self.is_loading = false;
            match res {
                Ok(snapshot) => {
                    // Keep only marks that still exist and remain unprotected.
                    let valid_ids: BTreeSet<u32> = snapshot
                        .generations
                        .iter()
                        .filter(|g| !g.is_protected())
                        .map(|g| g.id)
                        .collect();
                    self.marked.retain(|id| valid_ids.contains(id));

                    let gen_count = snapshot.generations.len();
                    let total_paths = snapshot.ref_counts.iter().filter(|&&rc| rc > 0).count();
                    let total_bytes = snapshot.total_tracked_bytes();
                    self.snapshot = snapshot;
                    if self.cursor >= gen_count {
                        self.cursor = gen_count.saturating_sub(1);
                    }
                    self.status = format!(
                        "Loaded {gen_count} generations ({total_paths} paths, {}).",
                        format_bytes(total_bytes)
                    );
                }
                Err(err) => {
                    self.status = format!("Scan error: {err}");
                }
            }
        }
    }

    pub fn current_generation(&self) -> Option<&Generation> {
        self.snapshot.generations.get(self.cursor)
    }

    pub fn marked_generations(&self) -> Vec<&Generation> {
        self.snapshot
            .generations
            .iter()
            .filter(|g| self.marked.contains(&g.id))
            .collect()
    }

    pub fn overview(&self) -> StoreOverview {
        self.snapshot.compute_overview(&self.marked)
    }

    pub fn adjust_scroll(&mut self, visible_rows: usize) {
        if visible_rows == 0 {
            return;
        }
        if self.cursor < self.scroll {
            self.scroll = self.cursor;
        } else if self.cursor >= self.scroll + visible_rows {
            self.scroll = self.cursor + 1 - visible_rows;
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        match &self.modal {
            Modal::None => self.handle_main_key(key.code),
            Modal::Rename { .. } => self.handle_rename_key(key.code),
            Modal::ConfirmDelete => self.handle_delete_modal_key(key.code),
            Modal::ConfirmGc => self.handle_gc_modal_key(key.code),
            Modal::Diff { .. } => self.handle_diff_modal_key(key.code),
        }
    }

    fn handle_main_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            KeyCode::Tab => {
                self.focus = match self.focus {
                    Focus::Generations => Focus::Details,
                    Focus::Details => Focus::Generations,
                };
            }
            KeyCode::Up | KeyCode::Char('k') if self.cursor > 0 => {
                self.cursor -= 1;
            }
            KeyCode::Down | KeyCode::Char('j')
                if self.cursor + 1 < self.snapshot.generations.len() =>
            {
                self.cursor += 1;
            }
            KeyCode::Home | KeyCode::Char('g') => {
                // `g` triggers GC confirmation unless user is jumping with Home.
                if matches!(code, KeyCode::Home) {
                    self.cursor = 0;
                } else if !self.is_loading {
                    self.modal = Modal::ConfirmGc;
                }
            }
            KeyCode::End if !self.snapshot.generations.is_empty() => {
                self.cursor = self.snapshot.generations.len() - 1;
            }
            KeyCode::Char('R') if !self.is_loading => {
                self.start_scan();
            }
            KeyCode::Char(' ') => self.toggle_mark(),
            KeyCode::Char('r') => {
                if let Some(generation) = self.current_generation() {
                    self.modal = Modal::Rename {
                        input: generation.label.clone().unwrap_or_default(),
                    };
                }
            }
            KeyCode::Char('d') if !self.is_loading => {
                if self.marked.is_empty() {
                    self.status = "No generations marked — press Space to select one first.".into();
                } else {
                    self.modal = Modal::ConfirmDelete;
                }
            }
            KeyCode::Char('v') if !self.is_loading => self.open_diff(),
            _ => {}
        }
    }

    fn open_diff(&mut self) {
        let Some(selected) = self.current_generation() else {
            return;
        };
        let active_path = if !self.snapshot.booted_store_path.is_empty() {
            self.snapshot.booted_store_path.clone()
        } else {
            self.snapshot.current_store_path.clone()
        };
        if active_path.is_empty() {
            self.status = "Could not determine active system path.".into();
            return;
        }
        if selected.store_path == active_path {
            self.status = format!(
                "Generation #{} is already the active system — pick another to diff.",
                selected.id
            );
            return;
        }

        let from = selected.store_path.clone();
        let title = format!(" Package Diff: #{} {} → active ", selected.id, selected.display_label());
        match query_diff(&from, &active_path) {
            Ok(entries) => {
                self.modal = Modal::Diff {
                    title,
                    entries,
                    scroll: 0,
                };
            }
            Err(err) => {
                self.status = format!("Diff failed: {err}");
            }
        }
    }

    fn handle_rename_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc => {
                self.modal = Modal::None;
                self.status = "Rename canceled.".into();
            }
            KeyCode::Enter => {
                if let Modal::Rename { input } = &self.modal
                    && let Some(generation) = self.snapshot.generations.get_mut(self.cursor)
                {
                    let trimmed = input.trim().to_string();
                    let id = generation.id;
                    let key = generation.store_path.clone();
                    if trimmed.is_empty() {
                        generation.label = None;
                        self.labels.remove(&key);
                        self.status = match save_labels(&self.labels) {
                            Ok(_) => format!("Cleared custom label for #{id}."),
                            Err(e) => format!("Failed saving labels: {e}"),
                        };
                    } else {
                        generation.label = Some(trimmed.clone());
                        self.labels.insert(key, trimmed.clone());
                        self.status = match save_labels(&self.labels) {
                            Ok(path) => format!("Saved label '{trimmed}' for #{id} ({})", path.display()),
                            Err(e) => format!("Failed saving labels: {e}"),
                        };
                    }
                }
                self.modal = Modal::None;
            }
            KeyCode::Backspace => {
                if let Modal::Rename { input } = &mut self.modal {
                    input.pop();
                }
            }
            KeyCode::Char(c) => {
                if let Modal::Rename { input } = &mut self.modal
                    && input.chars().count() < 32
                {
                    input.push(c);
                }
            }
            _ => {}
        }
    }

    fn handle_delete_modal_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                self.modal = Modal::None;
                self.status = "Deletion canceled.".into();
            }
            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                let ids: Vec<u32> = self.marked.iter().copied().collect();
                self.modal = Modal::None;
                if !ids.is_empty() {
                    self.pending_command = Some(PendingCommand::DeleteGenerations(ids));
                }
            }
            _ => {}
        }
    }

    fn handle_gc_modal_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                self.modal = Modal::None;
                self.status = "Garbage collection canceled.".into();
            }
            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                self.modal = Modal::None;
                self.pending_command = Some(PendingCommand::GarbageCollect);
            }
            _ => {}
        }
    }

    fn handle_diff_modal_key(&mut self, code: KeyCode) {
        if let Modal::Diff { entries, scroll, .. } = &mut self.modal {
            match code {
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') | KeyCode::Char('v') => {
                    self.modal = Modal::None;
                }
                KeyCode::Down | KeyCode::Char('j') if *scroll + 1 < entries.len() => {
                    *scroll += 1;
                }
                KeyCode::Up | KeyCode::Char('k') if *scroll > 0 => {
                    *scroll -= 1;
                }
                KeyCode::PageDown => {
                    *scroll = (*scroll + 10).min(entries.len().saturating_sub(1));
                }
                KeyCode::PageUp => {
                    *scroll = scroll.saturating_sub(10);
                }
                _ => {}
            }
        }
    }

    fn toggle_mark(&mut self) {
        let Some(generation) = self.current_generation() else {
            return;
        };
        if generation.is_protected() {
            let reason = if generation.is_booted && generation.is_profile_current {
                "booted & active profile"
            } else if generation.is_booted {
                "currently booted"
            } else {
                "active profile target"
            };
            self.status = format!("Generation #{} is protected ({reason}).", generation.id);
            return;
        }
        let id = generation.id;
        if self.marked.insert(id) {
            self.status = format!("Marked #{id} for deletion.");
        } else {
            self.marked.remove(&id);
            self.status = format!("Unmarked #{id}.");
        }
    }
}

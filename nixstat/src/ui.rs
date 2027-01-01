use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};

use crate::{
    app::{App, Focus, Modal},
    data::{DiffEntry, DiffKind, format_bytes},
};

const ACCENT: Color = Color::Cyan;
const MUTED: Color = Color::DarkGray;
const WARN: Color = Color::Yellow;
const DANGER: Color = Color::LightRed;
const OK: Color = Color::Green;

pub fn render(frame: &mut Frame, app: &mut App) {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Top summary bar
            Constraint::Min(14),   // Main 2x2 grid
            Constraint::Length(4), // Keybindings + status line
        ])
        .split(frame.area());

    render_header(frame, app, root[0]);
    render_main(frame, app, root[1]);
    render_footer(frame, app, root[2]);

    match &app.modal {
        Modal::None => {}
        Modal::Rename { input } => render_rename_modal(frame, app, input),
        Modal::ConfirmDelete => render_delete_modal(frame, app),
        Modal::ConfirmGc => render_gc_modal(frame, app),
        Modal::Diff {
            title,
            entries,
            scroll,
        } => render_diff_modal(frame, title, entries, *scroll),
    }
}

fn render_header(frame: &mut Frame, app: &App, area: Rect) {
    let overview = app.overview();
    let badge = if app.is_loading {
        Span::styled("  SCANNING...  ", Style::default().fg(WARN).add_modifier(Modifier::BOLD))
    } else {
        Span::styled("  LIVE  ", Style::default().fg(OK).add_modifier(Modifier::BOLD))
    };

    let header_text = Line::from(vec![
        Span::styled(
            " nixstat ",
            Style::default()
                .fg(Color::Black)
                .bg(ACCENT)
                .add_modifier(Modifier::BOLD),
        ),
        badge,
        Span::raw("│  Tracked store: "),
        Span::styled(
            format_bytes(overview.total_bytes),
            Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
        ),
        Span::raw("  │  "),
        Span::styled(
            format!("{} gens", app.snapshot.generations.len()),
            Style::default().fg(Color::White),
        ),
        Span::raw("  │  Reclaimable: "),
        Span::styled(
            format_bytes(overview.selected_reclaimable_bytes),
            Style::default().fg(DANGER).add_modifier(Modifier::BOLD),
        ),
    ]);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(ACCENT));
    frame.render_widget(Paragraph::new(header_text).block(block), area);
}

fn render_main(frame: &mut Frame, app: &mut App, area: Rect) {
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(54), Constraint::Percentage(46)])
        .split(area);

    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
        .split(columns[0]);

    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(columns[1]);

    render_generations(frame, app, left[0]);
    render_selection_summary(frame, app, left[1]);
    render_overlap(frame, app, right[0]);
    render_details(frame, app, right[1]);
}

fn render_generations(frame: &mut Frame, app: &mut App, area: Rect) {
    let border_color = if app.focus == Focus::Generations {
        ACCENT
    } else {
        MUTED
    };
    let block = Block::default()
        .title(" Generations ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));
    let inner_height = block.inner(area).height as usize;
    let visible_rows = inner_height.saturating_sub(2);
    app.adjust_scroll(visible_rows);

    let mut lines = vec![
        Line::from(Span::styled(
            "   SEL  GEN   LABEL                SIZE",
            Style::default().fg(MUTED).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            " ───────────────────────────────────────────",
            Style::default().fg(MUTED),
        )),
    ];

    if app.snapshot.generations.is_empty() {
        let msg = if app.is_loading {
            "   Scanning system generations..."
        } else {
            "   No system generations found."
        };
        lines.push(Line::from(Span::styled(msg, Style::default().fg(MUTED))));
    } else {
        let end = (app.scroll + visible_rows.max(1)).min(app.snapshot.generations.len());
        for idx in app.scroll..end {
            let generation = &app.snapshot.generations[idx];
            let is_selected = idx == app.cursor;
            let is_marked = app.marked.contains(&generation.id);

            let pointer = if is_selected { "▸ " } else { "  " };
            let checkbox = if generation.is_protected() {
                "[*]"
            } else if is_marked {
                "[x]"
            } else {
                "[ ]"
            };

            let raw_label = generation.display_label();
            let suffix = match (generation.is_booted, generation.is_profile_current) {
                (true, true) => " *",
                (true, false) => " B",
                (false, true) => " P",
                (false, false) => "",
            };
            let max_label = 19usize.saturating_sub(suffix.len());
            let truncated: String = if raw_label.chars().count() > max_label {
                raw_label.chars().take(max_label.saturating_sub(1)).collect::<String>() + "…"
            } else {
                raw_label
            };
            let label = format!("{truncated}{suffix}");

            let row_style = if is_selected {
                Style::default()
                    .bg(Color::Rgb(35, 50, 65))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };

            let check_style = if generation.is_protected() {
                row_style.fg(OK)
            } else if is_marked {
                row_style.fg(DANGER)
            } else {
                row_style.fg(MUTED)
            };

            lines.push(Line::from(vec![
                Span::styled(format!(" {pointer}"), row_style.fg(ACCENT)),
                Span::styled(checkbox, check_style),
                Span::styled(format!("  #{:<3} ", generation.id), row_style.fg(Color::White)),
                Span::styled(format!("{label:<19}"), row_style),
                Span::styled(
                    format!(" {:>8}", format_bytes(generation.closure_bytes)),
                    row_style.fg(ACCENT),
                ),
            ]));
        }
    }

    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn render_selection_summary(frame: &mut Frame, app: &App, area: Rect) {
    let overview = app.overview();
    let marked_count = app.marked.len();

    let block = Block::default()
        .title(" Selection Summary ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(MUTED));

    let lines = vec![
        Line::from(vec![
            Span::raw(" Marked for deletion : "),
            Span::styled(
                format!("{marked_count} gen(s)"),
                Style::default()
                    .fg(if marked_count > 0 { DANGER } else { Color::White })
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::raw(" Exact freed space   : "),
            Span::styled(
                format_bytes(overview.selected_reclaimable_bytes),
                Style::default().fg(DANGER).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::raw(" Shared kept intact  : "),
            Span::styled(
                format_bytes(overview.selected_shared_kept_bytes),
                Style::default().fg(OK),
            ),
        ]),
        Line::from(vec![
            Span::raw(" Max vs active gen   : "),
            Span::styled(
                format_bytes(overview.max_reclaimable_bytes),
                Style::default().fg(WARN),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            " [*] protected  * boot+profile  B booted  P profile",
            Style::default().fg(OK),
        )),
        Line::from(Span::styled(
            " Labels: ~/.local/share/nixstat/labels.json",
            Style::default().fg(MUTED),
        )),
    ];

    frame.render_widget(
        Paragraph::new(lines).block(block).wrap(Wrap { trim: false }),
        area,
    );
}

fn render_overlap(frame: &mut Frame, app: &App, area: Rect) {
    let overview = app.overview();
    let total = overview.total_bytes.max(1);
    let bar_width = area.width.saturating_sub(5) as usize;

    let block = Block::default()
        .title(format!(" Store Overlap ({} paths) ", overview.total_paths))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(MUTED));

    let rows = [
        ("Shared (all gens)", overview.shared_all_bytes, OK),
        ("Shared (2+ gens)", overview.shared_some_bytes, Color::Blue),
        ("Unique to active", overview.unique_current_bytes, WARN),
        ("Freed if deleted", overview.selected_reclaimable_bytes, DANGER),
        ("Other unique", overview.other_unique_bytes, Color::Magenta),
    ];

    let mut lines = Vec::new();
    for (title, bytes, color) in rows {
        let pct = (bytes as f64 / total as f64 * 100.0).round() as u64;
        let filled = ((bytes as f64 / total as f64) * bar_width as f64).round() as usize;
        let filled = filled.min(bar_width);
        let empty = bar_width.saturating_sub(filled);

        lines.push(Line::from(vec![
            Span::styled(format!(" {title:<19}"), Style::default().fg(Color::White)),
            Span::styled(
                format!("{:>9}", format_bytes(bytes)),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("  {pct:>2}%"), Style::default().fg(MUTED)),
        ]));
        lines.push(Line::from(vec![
            Span::raw(" "),
            Span::styled("█".repeat(filled), Style::default().fg(color)),
            Span::styled(
                "░".repeat(empty),
                Style::default().fg(Color::Rgb(55, 55, 65)),
            ),
        ]));
    }

    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn render_details(frame: &mut Frame, app: &App, area: Rect) {
    let border_color = if app.focus == Focus::Details {
        ACCENT
    } else {
        MUTED
    };
    let title = match app.current_generation() {
        Some(g) => format!(" Details: #{} {} ", g.id, g.display_label()),
        None => " Details ".into(),
    };

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let Some(generation) = app.current_generation() else {
        let msg = if app.is_loading {
            " Waiting for scan..."
        } else {
            " No generation selected."
        };
        frame.render_widget(Paragraph::new(msg).block(block), area);
        return;
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled(" Created   ", Style::default().fg(MUTED)),
            Span::raw(&generation.created),
        ]),
        Line::from(vec![
            Span::styled(" Host      ", Style::default().fg(MUTED)),
            Span::styled(
                &generation.host,
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("  ({})", generation.nixos_version),
                Style::default().fg(MUTED),
            ),
        ]),
        Line::from(vec![
            Span::styled(" Desktop   ", Style::default().fg(MUTED)),
            Span::raw(&generation.desktop),
        ]),
        Line::from(vec![
            Span::styled(" Closure   ", Style::default().fg(MUTED)),
            Span::raw(format!(
                "{} ({} paths)",
                format_bytes(generation.closure_bytes),
                generation.closure_paths
            )),
        ]),
        Line::from(vec![
            Span::styled(" Unique    ", Style::default().fg(MUTED)),
            Span::styled(
                format!(
                    "{} ({} paths)",
                    format_bytes(generation.unique_bytes),
                    generation.unique_paths
                ),
                Style::default().fg(if generation.is_protected() { WARN } else { DANGER }),
            ),
        ]),
        Line::from(vec![
            Span::styled(" Overlap   ", Style::default().fg(MUTED)),
            Span::raw(format!(
                "{}% of bytes shared with active",
                generation.overlap_with_current_pct
            )),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            " Top unique paths (only in this gen):",
            Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
        )),
    ];

    if generation.top_unique.is_empty() {
        lines.push(Line::from(Span::styled(
            "   (none — all paths shared with another generation)",
            Style::default().fg(MUTED),
        )));
    } else {
        for pkg in &generation.top_unique {
            let name: String = if pkg.name.chars().count() > 26 {
                pkg.name.chars().take(25).collect::<String>() + "…"
            } else {
                pkg.name.clone()
            };
            lines.push(Line::from(vec![
                Span::raw(format!("  - {name:<26}")),
                Span::styled(format!("{:>9}", format_bytes(pkg.size_bytes)), Style::default().fg(ACCENT)),
            ]));
        }
    }

    frame.render_widget(
        Paragraph::new(lines).block(block).wrap(Wrap { trim: false }),
        area,
    );
}

fn render_footer(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(MUTED));

    let keys = Line::from(vec![
        Span::styled(" [↑/↓]", Style::default().fg(ACCENT)),
        Span::raw(" Move  "),
        Span::styled("[Space]", Style::default().fg(ACCENT)),
        Span::raw(" Mark  "),
        Span::styled("[r]", Style::default().fg(ACCENT)),
        Span::raw(" Label  "),
        Span::styled("[d]", Style::default().fg(DANGER)),
        Span::raw(" Delete  "),
        Span::styled("[v]", Style::default().fg(ACCENT)),
        Span::raw(" Diff  "),
        Span::styled("[g]", Style::default().fg(WARN)),
        Span::raw(" GC  "),
        Span::styled("[R]", Style::default().fg(ACCENT)),
        Span::raw(" Refresh  "),
        Span::styled("[q]", Style::default().fg(ACCENT)),
        Span::raw(" Quit"),
    ]);

    let status = Line::from(Span::styled(
        format!(" {}", app.status),
        Style::default().fg(MUTED),
    ));

    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height >= 1 {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(0)])
            .split(inner);
        frame.render_widget(Paragraph::new(keys), rows[0]);
        if rows[1].height > 0 {
            frame.render_widget(Paragraph::new(status), rows[1]);
        }
    }
}

fn render_rename_modal(frame: &mut Frame, app: &App, input: &str) {
    let area = centered_rect(56, 8, frame.area());
    frame.render_widget(Clear, area);

    let gen_id = app.current_generation().map(|g| g.id).unwrap_or(0);
    let block = Block::default()
        .title(format!(" Label Generation #{gen_id} "))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(ACCENT));

    let text = vec![
        Line::from(" Stored in ~/.local/share/nixstat/labels.json"),
        Line::from(" (Leave empty and press Enter to reset to auto-label.)"),
        Line::from(""),
        Line::from(vec![
            Span::styled(" > ", Style::default().fg(ACCENT)),
            Span::styled(
                format!("{input}_"),
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(" [Enter] Save   [Esc] Cancel", Style::default().fg(MUTED))),
    ];

    frame.render_widget(Paragraph::new(text).block(block), area);
}

fn render_delete_modal(frame: &mut Frame, app: &App) {
    let area = centered_rect(62, 12, frame.area());
    frame.render_widget(Clear, area);

    let marked = app.marked_generations();
    let overview = app.overview();
    let block = Block::default()
        .title(" Confirm Generation Deletion ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(DANGER));

    let mut lines = vec![
        Line::from(format!(
            " Run sudo nix-env --delete-generations for {} generation(s)?",
            marked.len()
        )),
        Line::from(""),
    ];

    for g in marked.iter().take(4) {
        lines.push(Line::from(vec![
            Span::styled(
                format!("  - #{:<3} {:<20}", g.id, g.display_label()),
                Style::default().fg(DANGER),
            ),
            Span::raw(format!(" (unique {})", format_bytes(g.unique_bytes))),
        ]));
    }
    if marked.len() > 4 {
        lines.push(Line::from(format!("  ... and {} more", marked.len() - 4)));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::raw(" Exact freed after GC: "),
        Span::styled(
            format_bytes(overview.selected_reclaimable_bytes),
            Style::default().fg(DANGER).add_modifier(Modifier::BOLD),
        ),
    ]));
    lines.push(Line::from(Span::styled(
        " [y/Enter] Run with sudo   [n/Esc] Cancel",
        Style::default().fg(MUTED),
    )));

    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn render_gc_modal(frame: &mut Frame, _app: &App) {
    let area = centered_rect(58, 8, frame.area());
    frame.render_widget(Clear, area);

    let block = Block::default()
        .title(" Confirm Garbage Collection ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(WARN));

    let lines = vec![
        Line::from(" Run `sudo nix-collect-garbage` to remove unreferenced"),
        Line::from(" paths from /nix/store? (Keeps all remaining generations.)"),
        Line::from(""),
        Line::from(Span::styled(
            " Tip: delete old generations with [d] first to free space.",
            Style::default().fg(MUTED),
        )),
        Line::from(""),
        Line::from(Span::styled(
            " [y/Enter] Run with sudo   [n/Esc] Cancel",
            Style::default().fg(MUTED),
        )),
    ];

    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn render_diff_modal(frame: &mut Frame, title: &str, entries: &[DiffEntry], scroll: usize) {
    let area = centered_rect(82, frame.area().height.saturating_sub(6).max(10), frame.area());
    frame.render_widget(Clear, area);

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(ACCENT));

    let inner_height = block.inner(area).height as usize;
    let body_rows = inner_height.saturating_sub(2);
    let end = (scroll + body_rows).min(entries.len());

    let mut lines = Vec::new();
    for entry in &entries[scroll..end] {
        let (symbol, color) = match entry.kind {
            DiffKind::Added => ("+", OK),
            DiffKind::Removed => ("-", DANGER),
            DiffKind::Changed => ("~", WARN),
        };
        lines.push(Line::from(vec![
            Span::styled(
                format!(" {symbol} "),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
            Span::raw(&entry.text),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(
        Line::from(Span::styled(
            format!(
                " {}-{} / {}   [↑/↓/PgUp/PgDn] Scroll   [Esc/q/v] Close",
                if entries.is_empty() { 0 } else { scroll + 1 },
                end,
                entries.len()
            ),
            Style::default().fg(MUTED),
        ))
        .alignment(Alignment::Center),
    );

    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn centered_rect(width_pct: u16, height: u16, area: Rect) -> Rect {
    let w = (area.width * width_pct / 100).max(40).min(area.width);
    let h = height.min(area.height);
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    Rect::new(x, y, w, h)
}

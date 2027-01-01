mod app;
mod data;
mod labels;
mod nix;
mod ui;

use std::env;
use std::io::{self, Write};
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use app::{App, PendingCommand};
use crossterm::event::{self, Event};
use data::format_bytes;
use labels::load_labels;
use nix::scan_system;

fn main() -> io::Result<()> {
    if env::args().nth(1).as_deref() == Some("--dump") {
        let labels = load_labels();
        let (tx, _rx) = mpsc::channel();
        match scan_system(&labels, &tx) {
            Ok(snapshot) => {
                let marked = std::collections::BTreeSet::new();
                let ov = snapshot.compute_overview(&marked);
                println!(
                    "Tracked store: {} across {} gens ({} unique paths)",
                    format_bytes(ov.total_bytes),
                    snapshot.generations.len(),
                    ov.total_paths
                );
                println!(
                    "Shared(all): {}  Shared(2+): {}  Unique(active): {}  Other unique: {}",
                    format_bytes(ov.shared_all_bytes),
                    format_bytes(ov.shared_some_bytes),
                    format_bytes(ov.unique_current_bytes),
                    format_bytes(ov.other_unique_bytes),
                );
                for g in &snapshot.generations {
                    let flag = match (g.is_booted, g.is_profile_current) {
                        (true, true) => "*",
                        (true, false) => "B",
                        (false, true) => "P",
                        (false, false) => " ",
                    };
                    println!(
                        "  #{:<3} {flag} {:<18} {:>9}  uniq {:>9}  {:>3}%  {}",
                        g.id,
                        g.display_label(),
                        format_bytes(g.closure_bytes),
                        format_bytes(g.unique_bytes),
                        g.overlap_with_current_pct,
                        g.created
                    );
                }
            }
            Err(e) => {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }

    let mut app = App::new();

    loop {
        let mut terminal = ratatui::init();
        let res = run(&mut terminal, &mut app);
        ratatui::restore();
        res?;

        if let Some(cmd) = app.pending_command.take() {
            execute_privileged(&cmd);
            app.start_scan();
            continue;
        }
        break;
    }

    Ok(())
}

fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> io::Result<()> {
    while !app.should_quit && app.pending_command.is_none() {
        app.poll_background();
        terminal.draw(|frame| ui::render(frame, app))?;

        if event::poll(Duration::from_millis(80))?
            && let Event::Key(key) = event::read()?
        {
            app.handle_key(key);
        }
    }
    Ok(())
}

fn execute_privileged(cmd: &PendingCommand) {
    match cmd {
        PendingCommand::DeleteGenerations(ids) => {
            let mut args = vec![
                "nix-env".to_string(),
                "-p".into(),
                "/nix/var/nix/profiles/system".into(),
                "--delete-generations".into(),
            ];
            for id in ids {
                args.push(id.to_string());
            }
            println!("\nRunning: sudo {}", args.join(" "));
            let status = Command::new("sudo").args(&args).status();
            println!("\nFinished with: {status:?}");
        }
        PendingCommand::GarbageCollect => {
            println!("\nRunning: sudo nix-collect-garbage");
            let status = Command::new("sudo").arg("nix-collect-garbage").status();
            println!("\nFinished with: {status:?}");
        }
    }

    print!("\nPress Enter to return to nixstat...");
    let _ = io::stdout().flush();
    let mut buf = String::new();
    let _ = io::stdin().read_line(&mut buf);
}

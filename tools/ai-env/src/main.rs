//! `ai-env` — read-only inventory and model catalogue snapshots.
//!
//! Subcommands:
//!   ai-env models snapshot   Snapshot `opencode models` and report changes.
//!   ai-env inventory         Inventory skills, MCP servers, and versions.
//!
//! The binary never prints secrets. It writes only counts, paths, and exit
//! codes. The Rust port runs beside the legacy Python during the parallel
//! period and writes to `~/.local/share/ai-env-review-rs/`.

mod cmd;
mod inventory;
mod json;
mod model_snapshot;
mod paths;
mod references_index;
mod signals;
mod time;

use paths::Paths;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("ai-env: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let paths = Paths::from_env()?;
    match args {
        [] => {
            usage();
            Ok(())
        }
        [flag] if flag == "--help" || flag == "-h" => {
            usage();
            Ok(())
        }
        [cmd] if cmd == "models" => {
            let report = model_snapshot::run(&paths)?;
            println!("snapshot: {}", report.snapshot_path.display());
            println!("digest:   {}", report.digest_path.display());
            println!(
                "added={} removed={} highlighted={}",
                report.added, report.removed, report.highlighted
            );
            Ok(())
        }
        [cmd, sub] if cmd == "models" && sub == "snapshot" => {
            let report = model_snapshot::run(&paths)?;
            println!("snapshot: {}", report.snapshot_path.display());
            println!("digest:   {}", report.digest_path.display());
            println!(
                "added={} removed={} highlighted={}",
                report.added, report.removed, report.highlighted
            );
            Ok(())
        }
        [cmd] if cmd == "signals" => {
            let report = signals::run(&paths)?;
            println!("digest: {}", report.path.display());
            println!("releases={} issues={}", report.releases, report.issues);
            Ok(())
        }
        [cmd] if cmd == "references" => {
            let report = references_index::run(&paths)?;
            println!("index: {}", report.index_path.display());
            println!("skills={}", report.skills);
            Ok(())
        }
        [cmd] if cmd == "inventory" => {
            let report = inventory::run(&paths)?;
            println!("report: {}", report.report_path.display());
            println!(
                "skills={} mcp_servers={} warnings={}",
                report.skills, report.mcp_servers, report.warnings
            );
            Ok(())
        }
        [flag, ..] if flag.starts_with('-') => Err(format!("unknown option: {flag}")),
        [cmd, ..] => Err(format!("unknown command: {cmd}")),
    }
}

fn usage() {
    println!("Usage: ai-env <command>");
    println!();
    println!("Commands:");
    println!("  models snapshot   Snapshot the opencode model catalogue and diff it.");
    println!("  inventory         Inventory skills, MCP servers, and versions.");
    println!("  references        Regenerate ~/references/INDEX.md from SKILL.md files.");
    println!("  signals           Collect weekly AI-environment signals via gh.");
    println!("  --help            Show this message.");
}

#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-userdaemons — per-user daemon inventory CLI.
//!
//! Usage: sigmaos-userdaemons list|summary|idle-linger [root]
//! Env SIGMAOS_ROOT overrides / (default live system).

use std::path::PathBuf;
use std::process::ExitCode;
use user_daemons as lib;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: sigmaos-userdaemons <list|summary|idle-linger> [root]");
        return ExitCode::from(2);
    }
    let root = args.get(2).map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var("SIGMAOS_ROOT").unwrap_or_else(|_| "/".into()))
    });
    let users = lib::inventory(&root, 1000);
    match args[1].as_str() {
        "list" => {
            for u in &users {
                println!(
                    "uid {:>6} {:<16} mgr={} linger={} units={}",
                    u.uid, u.name, u.manager_running, u.linger, u.unit_count
                );
            }
            println!("{} user(s)", users.len());
            ExitCode::SUCCESS
        }
        "summary" => {
            for (k, n) in lib::summary(&users) {
                println!("{k}: {n}");
            }
            ExitCode::SUCCESS
        }
        "idle-linger" => {
            let idle = lib::idle_linger(&users);
            for u in &idle {
                println!("{} (uid {}): linger on, manager not running", u.name, u.uid);
            }
            println!("{} idle-linger user(s)", idle.len());
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: sigmaos-userdaemons <list|summary|idle-linger> [root]");
            ExitCode::from(2)
        }
    }
}

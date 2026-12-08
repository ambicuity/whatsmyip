// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Repository checks: file headers, private paths, offline build.

mod headers;
mod land;
mod offline;
mod private;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// Text files the offline check reads in a build directory.
const OFFLINE_EXTENSIONS: [&str; 3] = ["html", "js", "css"];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("check-headers") => check_headers(),
        Some("check-private") => check_private(),
        Some("check-offline") => match args.get(1) {
            Some(dir) => check_offline(Path::new(dir)),
            None => Err("usage: cargo xtask check-offline <dir>".to_string()),
        },
        Some("land-mask") => match (args.get(1), args.get(2)) {
            (Some(input), Some(output)) => land::land_mask(Path::new(input), Path::new(output)),
            _ => Err("usage: cargo xtask land-mask <geojson> <out>".to_string()),
        },
        _ => Err(
            "usage: cargo xtask <check-headers | check-private | check-offline <dir> | land-mask <geojson> <out>>".to_string(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// Paths git tracks or would add (tracked plus untracked, not ignored).
fn repo_files() -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .args(["ls-files", "--cached", "--others", "--exclude-standard"])
        .output()
        .map_err(|e| format!("could not run git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git ls-files failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect())
}

/// Turns a list of problems into a failing result with one line per problem.
fn report(title: &str, problems: Vec<String>) -> Result<(), String> {
    if problems.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{title} ({}):\n  {}",
        problems.len(),
        problems.join("\n  ")
    ))
}

fn check_headers() -> Result<(), String> {
    let mut problems = Vec::new();
    for file in repo_files()? {
        let path = Path::new(&file);
        if headers::is_exempt(path) || !path.is_file() {
            continue;
        }
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let gaps = headers::missing(path, &text);
                if !gaps.is_empty() {
                    problems.push(format!("{file}: missing {}", gaps.join(", ")));
                }
            }
            Err(_) => problems.push(format!("{file}: not UTF-8 text and not in the exempt list")),
        }
    }
    report("files without the project header", problems)
}

fn check_private() -> Result<(), String> {
    report(
        "private paths that git would commit",
        private::violations(&repo_files()?),
    )
}

fn text_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_dir() {
            text_files(&path, out)?;
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| OFFLINE_EXTENSIONS.contains(&e))
        {
            out.push(path);
        }
    }
    Ok(())
}

fn check_offline(dir: &Path) -> Result<(), String> {
    let mut files = Vec::new();
    text_files(dir, &mut files)?;
    let mut problems = Vec::new();
    for path in files {
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let name = path.display().to_string();
        problems.extend(
            offline::external_refs(&name, &text)
                .into_iter()
                .map(|u| format!("{name}: {u}")),
        );
    }
    report("external resources in the build", problems)
}

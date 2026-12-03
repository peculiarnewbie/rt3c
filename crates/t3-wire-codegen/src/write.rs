//! rustfmt, splitting into files of at most 800 lines, and writing only what changed.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::HEADER;

/// The repository's limit (scripts/guardrails.mjs).
const MAX_LINES: usize = 800;
const MARKER: &str = "// @@t3-wire-codegen chunk@@";

pub fn rustfmt(src: &str) -> String {
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("rustfmt on PATH");
    let mut stdin = child.stdin.take().expect("stdin");
    let input = src.to_string();
    let feeder = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let out = child.wait_with_output().expect("rustfmt runs");
    feeder.join().expect("feeder").expect("write to rustfmt");
    if !out.status.success() {
        let dump = std::env::temp_dir().join("t3-wire-codegen-failed.rs");
        let _ = std::fs::write(&dump, src);
        panic!("rustfmt failed (input saved to {})", dump.display());
    }
    String::from_utf8(out.stdout).expect("utf-8")
}

/// Formats every chunk with one rustfmt call.
fn format_chunks(chunks: &[String]) -> Vec<String> {
    if chunks.is_empty() {
        return Vec::new();
    }
    let joined = chunks.join(&format!("\n{MARKER}\n"));
    let formatted = rustfmt(&joined);
    let out: Vec<String> = formatted
        .split(&format!("{MARKER}\n"))
        .map(|c| format!("{}\n", c.trim_matches('\n')))
        .collect();
    assert_eq!(out.len(), chunks.len(), "rustfmt moved a chunk marker");
    out
}

/// A module `dir/mod.rs` re-exporting `dir/part_NN.rs` files, each under [`MAX_LINES`].
pub fn parts(
    dir: &Path,
    doc: &str,
    part_header: &str,
    extra_mods: &[&str],
    chunks: &[String],
    mod_tail: &str,
) -> Vec<(PathBuf, String)> {
    let formatted = format_chunks(chunks);
    let header_lines = HEADER.lines().count() + part_header.lines().count() + 2;
    let budget = MAX_LINES - header_lines - 10;
    let mut parts: Vec<Vec<&str>> = vec![Vec::new()];
    let mut used = 0;
    for c in &formatted {
        let lines = c.lines().count() + 1;
        if used + lines > budget && !parts.last().expect("one part").is_empty() {
            parts.push(Vec::new());
            used = 0;
        }
        parts.last_mut().expect("one part").push(c);
        used += lines;
    }
    let mut files = Vec::new();
    let mut mods: Vec<String> = extra_mods.iter().map(|m| m.to_string()).collect();
    for (i, part) in parts.iter().enumerate() {
        let name = format!("part_{i:02}");
        let body = part.join("\n");
        files.push((dir.join(format!("{name}.rs")), rustfmt(&format!("{HEADER}\n{part_header}\n{body}"))));
        mods.push(name);
    }
    let decls: String = mods.iter().map(|m| format!("mod {m};\n")).collect();
    let uses: String = mods.iter().map(|m| format!("pub use {m}::*;\n")).collect();
    files.push((dir.join("mod.rs"), rustfmt(&format!("{HEADER}{doc}\n\n{decls}\n{uses}{mod_tail}"))));
    for (path, src) in &files {
        let n = src.lines().count();
        assert!(n <= MAX_LINES, "{}: {n} lines (max {MAX_LINES}); a single type is too big", path.display());
    }
    files
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = entry.path();
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs") {
            out.push(p);
        }
    }
}

/// Makes `dir` hold exactly `files`: stale files are removed, unchanged ones not rewritten.
pub fn replace_dir(dir: &Path, files: &[(PathBuf, String)]) {
    let mut existing = Vec::new();
    rs_files(dir, &mut existing);
    for old in existing {
        if !files.iter().any(|(p, _)| *p == old) {
            std::fs::remove_file(&old).expect("remove stale file");
        }
    }
    for (path, src) in files {
        // Idempotent for what `parts` already formatted; formats the rest.
        let src = rustfmt(src);
        if std::fs::read_to_string(path).ok().as_deref() == Some(src.as_str()) {
            continue;
        }
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(path, src).expect("write generated file");
    }
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.path().is_dir() && std::fs::read_dir(entry.path()).is_ok_and(|mut d| d.next().is_none()) {
            let _ = std::fs::remove_dir(entry.path());
        }
    }
}

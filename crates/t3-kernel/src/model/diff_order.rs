//! The order the diff panel lists a turn's files in: dependencies before the files that import
//! them, tests after their source, generated files last, regrouped so each folder stays together.
//!
//! Upstream: `orderDiffFilesForReview` in `packages/client-runtime/src/diffFileOrder.ts`, with
//! its tests below. Upstream sorts paths with `localeCompare`; [`locale_compare`] approximates
//! the root collation for the characters paths use.

use std::cmp::Ordering;
use std::collections::{BTreeSet, BinaryHeap, HashMap, HashSet};

use super::diff::DiffFile;

const GENERATED_FILE_NAMES: &[&str] = &[
    "pnpm-lock.yaml",
    "yarn.lock",
    "package-lock.json",
    "npm-shrinkwrap.json",
    "bun.lock",
    "bun.lockb",
    "deno.lock",
    "Cargo.lock",
    "go.sum",
    "gradle.lockfile",
    "composer.lock",
    "Gemfile.lock",
    "packages.lock.json",
    "Pipfile.lock",
    "poetry.lock",
    "uv.lock",
    "flake.lock",
    "Podfile.lock",
    "pubspec.lock",
    "mix.lock",
];
const GENERATED_DIRECTORIES: &[&str] =
    &["__snapshots__", "__generated__", "dist", "build", "vendor"];
const TEST_DIRECTORIES: &[&str] = &["__tests__", "tests", "test"];
/// `.mts` also ends in `.ts`, so longer extensions come first.
const MODULE_EXTENSIONS: &[&str] = &[".mts", ".cts", ".mjs", ".cjs", ".tsx", ".jsx", ".ts", ".js"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tier {
    Source,
    Test,
    Generated,
}

fn tier(path: &str) -> Tier {
    let segments: Vec<&str> = path.split('/').collect();
    let (name, dirs) = segments
        .split_last()
        .map_or(("", &[][..]), |(n, d)| (*n, d));
    if GENERATED_FILE_NAMES.contains(&name)
        || name.ends_with(".snap")
        || name.ends_with(".min.js")
        || name.ends_with(".min.css")
        || name.contains(".generated.")
        || dirs.iter().any(|d| GENERATED_DIRECTORIES.contains(d))
    {
        return Tier::Generated;
    }
    if name.contains(".test.")
        || name.contains(".spec.")
        || dirs.iter().any(|d| TEST_DIRECTORIES.contains(d))
    {
        return Tier::Test;
    }
    Tier::Source
}

/// Sort weight of a character in ICU's root collation: white space, punctuation and symbols,
/// then digits, then letters (case-insensitively first).
fn collation_key(c: char) -> (u8, u32) {
    const PUNCTUATION: &str = " _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";
    if let Some(i) = PUNCTUATION.find(c) {
        (0, i as u32)
    } else if c.is_ascii_digit() {
        (1, c as u32)
    } else if c.is_alphabetic() {
        (2, c.to_lowercase().next().unwrap_or(c) as u32)
    } else {
        (0, 64 + c as u32)
    }
}

/// An approximation of JavaScript's `a.localeCompare(b)` for file paths.
pub fn locale_compare(a: &str, b: &str) -> Ordering {
    let primary = a
        .chars()
        .map(collation_key)
        .cmp(b.chars().map(collation_key));
    // Equal ignoring case: lowercase first, as ICU's tertiary level.
    primary.then_with(|| {
        a.chars()
            .map(|c| c.is_uppercase())
            .cmp(b.chars().map(|c| c.is_uppercase()))
    })
}

fn strip_extension(path: &str) -> &str {
    match (path.rfind('.'), path.rfind('/')) {
        (Some(dot), Some(slash)) if dot > slash => &path[..dot],
        (Some(dot), None) => &path[..dot],
        _ => path,
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or("")
}

fn base_name(path: &str) -> &str {
    strip_extension(file_name(path))
}

/// Import specifiers omit module extensions but keep dotted names such as `b.logic`.
fn strip_module_extension(path: &str) -> &str {
    MODULE_EXTENSIONS
        .iter()
        .find_map(|ext| path.strip_suffix(ext))
        .unwrap_or(path)
}

fn module_name(path: &str) -> &str {
    strip_module_extension(file_name(path))
}

fn resolve_relative(from: &str, specifier: &str) -> Option<String> {
    let mut segments: Vec<&str> = from.split('/').collect();
    segments.pop();
    for part in specifier.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                segments.pop()?;
            }
            _ => segments.push(part),
        }
    }
    Some(segments.join("/"))
}

/// Upstream `IMPORT_SPECIFIER`:
/// `/(?:\bfrom|\bimport|\brequire\s*\()\s*\(?\s*["']([^"']+)["']/g`.
fn import_specifiers(line: &str) -> Vec<&str> {
    let bytes = line.as_bytes();
    let skip_space = |mut i: usize| {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        i
    };
    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let boundary = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        let after_keyword = if !boundary {
            None
        } else if line[i..].starts_with("from") {
            Some(i + 4)
        } else if line[i..].starts_with("import") {
            Some(i + 6)
        } else if line[i..].starts_with("require") {
            let j = skip_space(i + 7);
            (bytes.get(j) == Some(&b'(')).then_some(j + 1)
        } else {
            None
        };
        let matched = after_keyword.and_then(|j| {
            let mut j = skip_space(j);
            if bytes.get(j) == Some(&b'(') {
                j += 1;
            }
            let j = skip_space(j);
            if !matches!(bytes.get(j), Some(b'"' | b'\'')) {
                return None;
            }
            let start = j + 1;
            let len = line[start..].find(['"', '\''])?;
            (len > 0).then(|| (&line[start..start + len], start + len + 1))
        });
        match matched {
            Some((specifier, end)) => {
                found.push(specifier);
                i = end;
            }
            None => i += line[i..].chars().next().map_or(1, char::len_utf8),
        }
    }
    found
}

struct ModuleMaps<'a> {
    exact: HashSet<&'a str>,
    by_path: HashMap<&'a str, &'a str>,
    by_name: HashMap<&'a str, &'a str>,
}

fn imported_paths<'a>(path: &str, lines: &[&str], maps: &ModuleMaps<'a>) -> BTreeSet<&'a str> {
    let mut imported = BTreeSet::new();
    for line in lines {
        for specifier in import_specifiers(line) {
            // Bundler queries such as `?worker` or `?url` name the same file.
            let specifier = specifier.split('?').next().unwrap_or("");
            let relative = specifier.starts_with('.');
            let resolved_path = if relative {
                resolve_relative(path, specifier)
            } else {
                Some(specifier.to_string())
            };
            let Some(resolved_path) = resolved_path.filter(|_| !specifier.is_empty()) else {
                continue;
            };
            let resolved = strip_module_extension(&resolved_path);
            // `.` or `..` that lands on the repository root can only mean its index file.
            let target = if resolved_path.is_empty() {
                maps.by_path.get("index").copied()
            } else {
                maps.exact
                    .get(resolved_path.as_str())
                    .copied()
                    .or_else(|| maps.by_path.get(resolved).copied())
                    .or_else(|| {
                        maps.by_path
                            .get(format!("{resolved}/index").as_str())
                            .copied()
                    })
                    .or_else(|| {
                        (!relative)
                            .then(|| maps.by_name.get(module_name(resolved)).copied())
                            .flatten()
                    })
            };
            if let Some(target) = target.filter(|t| *t != path) {
                imported.insert(target);
            }
        }
    }
    imported
}

/// Dependencies first; ties and cycles fall back to path order.
fn order_by_imports<'a>(
    paths: &[&'a str],
    imports: &HashMap<&str, BTreeSet<&str>>,
) -> Vec<&'a str> {
    let mut sorted = paths.to_vec();
    sorted.sort_by(|a, b| locale_compare(a, b));
    let index: HashMap<&str, usize> = sorted.iter().enumerate().map(|(i, p)| (*p, i)).collect();
    let count = sorted.len();
    let mut in_degree = vec![0usize; count];
    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (i, path) in sorted.iter().enumerate() {
        for dependency in imports.get(path).into_iter().flatten() {
            if let Some(&d) = index.get(dependency) {
                in_degree[i] += 1;
                dependents[d].push(i);
            }
        }
    }
    let mut ready: BinaryHeap<std::cmp::Reverse<usize>> = (0..count)
        .filter(|&i| in_degree[i] == 0)
        .map(std::cmp::Reverse)
        .collect();
    let mut emitted = vec![false; count];
    let mut next_remaining = 0;
    let mut ordered = Vec::with_capacity(count);
    for _ in 0..count {
        let next = match ready.pop() {
            Some(std::cmp::Reverse(i)) => i,
            None => {
                while emitted[next_remaining] {
                    next_remaining += 1;
                }
                next_remaining += 1;
                next_remaining - 1
            }
        };
        emitted[next] = true;
        ordered.push(sorted[next]);
        for &dependent in &dependents[next] {
            if emitted[dependent] {
                continue;
            }
            in_degree[dependent] -= 1;
            if in_degree[dependent] == 0 {
                ready.push(std::cmp::Reverse(dependent));
            }
        }
    }
    ordered
}

fn longest_prefix_position(
    name: &str,
    position_of: impl Fn(&str) -> Option<usize>,
) -> Option<usize> {
    let mut prefix = name;
    loop {
        if let Some(position) = position_of(prefix) {
            return Some(position);
        }
        match prefix.rfind('.') {
            Some(dot) if dot > 0 => prefix = &prefix[..dot],
            _ => return None,
        }
    }
}

/// `a.logic.test.ts` covers `a.logic.ts` while `a.browser.test.ts` covers `a.ts`; a source
/// beside the test wins over a same-named one in another folder.
fn tested_source_position(
    path: &str,
    source_positions: &HashMap<&str, usize>,
    path_positions: &HashMap<&str, usize>,
) -> usize {
    let directory = &path[..path.rfind('/').map_or(0, |i| i + 1)];
    let name = file_name(path);
    let name = [".test.", ".spec."]
        .iter()
        .filter_map(|marker| name.find(marker))
        .min()
        .map_or(name, |at| &name[..at]);
    longest_prefix_position(name, |prefix| {
        path_positions
            .get(format!("{directory}{prefix}").as_str())
            .copied()
    })
    .or_else(|| longest_prefix_position(name, |prefix| source_positions.get(prefix).copied()))
    .unwrap_or(usize::MAX)
}

/// Where each file, and each directory (with a trailing slash), first appears in `paths`
/// (upstream `diffFileTreePositions`).
pub fn diff_file_tree_positions(paths: &[&str]) -> HashMap<String, usize> {
    let mut positions = HashMap::new();
    for (index, path) in paths.iter().enumerate() {
        positions.insert(path.to_string(), index);
        let mut directory = String::new();
        let segments: Vec<&str> = path.split('/').collect();
        for segment in &segments[..segments.len() - 1] {
            directory.push_str(segment);
            directory.push('/');
            positions.entry(directory.clone()).or_insert(index);
        }
    }
    positions
}

/// Upstream `orderDiffFilesForReview`, over any file with a path and changed lines.
pub fn order_for_review<F>(
    files: Vec<F>,
    path_of: impl Fn(&F) -> &str,
    lines_of: impl Fn(&F) -> Vec<&str>,
) -> Vec<F> {
    let paths: Vec<String> = files.iter().map(|f| path_of(f).to_string()).collect();
    let lines: Vec<Vec<String>> = files
        .iter()
        .map(|f| lines_of(f).into_iter().map(String::from).collect())
        .collect();
    let order = review_order(&paths, &lines);
    let mut slots: Vec<Option<F>> = files.into_iter().map(Some).collect();
    order.into_iter().filter_map(|i| slots[i].take()).collect()
}

/// The review order of files named `file_paths` with changed `file_lines`, as indices.
fn review_order(file_paths: &[String], file_lines: &[Vec<String>]) -> Vec<usize> {
    // A type change (file to symlink) is a delete and an add under one path; keep both.
    let mut by_path: Vec<(&str, Vec<usize>)> = Vec::new();
    for (i, path) in file_paths.iter().enumerate() {
        let path = path.as_str();
        match by_path.iter_mut().find(|(p, _)| *p == path) {
            Some((_, members)) => members.push(i),
            None => by_path.push((path, vec![i])),
        }
    }
    let paths: Vec<&str> = by_path.iter().map(|(p, _)| *p).collect();
    let of_tier = |t: Tier| paths.iter().copied().filter(move |p| tier(p) == t);

    let sources: Vec<&str> = of_tier(Tier::Source).collect();
    let mut maps = ModuleMaps {
        exact: sources.iter().copied().collect(),
        by_path: HashMap::new(),
        by_name: HashMap::new(),
    };
    let mut ambiguous = HashSet::new();
    for &path in &sources {
        maps.by_path.insert(strip_module_extension(path), path);
        let name = module_name(path);
        if maps.by_name.insert(name, path).is_some() {
            ambiguous.insert(name);
        }
    }
    for name in ambiguous {
        maps.by_name.remove(name);
    }
    let mut imports: HashMap<&str, BTreeSet<&str>> = HashMap::new();
    for &path in &sources {
        let members = &by_path.iter().find(|(p, _)| *p == path).expect("listed").1;
        let lines: Vec<&str> = members
            .iter()
            .flat_map(|&i| file_lines[i].iter().map(String::as_str))
            .collect();
        imports.insert(path, imported_paths(path, &lines, &maps));
    }
    let ordered_source = order_by_imports(&sources, &imports);

    let mut source_positions: HashMap<&str, usize> = HashMap::new();
    let mut path_positions: HashMap<&str, usize> = HashMap::new();
    for (index, path) in ordered_source.iter().enumerate() {
        source_positions.entry(base_name(path)).or_insert(index);
        path_positions.insert(strip_extension(path), index);
    }
    let mut tests: Vec<&str> = of_tier(Tier::Test).collect();
    tests.sort_by(|a, b| {
        tested_source_position(a, &source_positions, &path_positions)
            .cmp(&tested_source_position(
                b,
                &source_positions,
                &path_positions,
            ))
            .then_with(|| locale_compare(a, b))
    });
    let mut generated: Vec<&str> = of_tier(Tier::Generated).collect();
    generated.sort_by(|a, b| locale_compare(a, b));

    let review: Vec<&str> = ordered_source
        .into_iter()
        .chain(tests)
        .chain(generated)
        .collect();
    // Regroup like a file tree: by each directory's first appearance, then the file's.
    let positions = diff_file_tree_positions(&review);
    let mut keyed: Vec<(Vec<usize>, &str)> = review
        .iter()
        .map(|&path| {
            let mut key = Vec::new();
            let mut directory = String::new();
            let segments: Vec<&str> = path.split('/').collect();
            for segment in &segments[..segments.len() - 1] {
                directory.push_str(segment);
                directory.push('/');
                key.push(positions[&directory]);
            }
            key.push(positions[path]);
            (key, path)
        })
        .collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0));

    keyed
        .into_iter()
        .flat_map(|(_, path)| {
            by_path
                .iter()
                .find(|(p, _)| *p == path)
                .expect("listed")
                .1
                .clone()
        })
        .collect()
}

/// A turn's files in review order.
pub fn order_diff_files_for_review(files: Vec<DiffFile>) -> Vec<DiffFile> {
    order_for_review(
        files,
        |f| f.path.as_str(),
        |f| {
            f.hunks
                .iter()
                .flat_map(|h| &h.lines)
                .filter(|l| l.kind != super::diff::DiffLineKind::Context)
                .map(|l| l.text.as_str())
                .collect()
        },
    )
}

#[cfg(test)]
#[path = "diff_order_tests.rs"]
mod tests;

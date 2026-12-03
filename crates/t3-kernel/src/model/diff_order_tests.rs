//! Upstream `packages/client-runtime/src/diffFileOrder.test.ts`.

use super::*;

#[derive(Clone, Debug, PartialEq)]
struct TestFile {
    name: String,
    additions: Vec<String>,
    deletions: Vec<String>,
}

fn file(name: &str) -> TestFile {
    with(name, &[])
}

fn with(name: &str, additions: &[&str]) -> TestFile {
    TestFile {
        name: name.into(),
        additions: additions.iter().map(|s| s.to_string()).collect(),
        deletions: Vec::new(),
    }
}

fn order_files(files: Vec<TestFile>) -> Vec<TestFile> {
    order_for_review(
        files,
        |f| f.name.as_str(),
        |f| {
            f.additions
                .iter()
                .chain(&f.deletions)
                .map(String::as_str)
                .collect()
        },
    )
}

fn order(files: Vec<TestFile>) -> Vec<String> {
    order_files(files).into_iter().map(|f| f.name).collect()
}

#[test]
fn source_before_tests_and_generated_files() {
    let source = ["src/app.ts", "src/dist.ts", "src/testing.ts"];
    let tests = [
        "src/__tests__/app.ts",
        "src/app.spec.tsx",
        "src/app.test.ts",
        "test/app.ts",
        "tests/helpers/app.ts",
    ];
    let generated = [
        "apps/web/package-lock.json",
        "dist/app.js",
        "packages/core/vendor/lib.js",
        "pnpm-lock.yaml",
        "public/app.min.js",
        "src/__snapshots__/app.ts",
        "src/api.generated.ts",
        "src/app.test.ts.snap",
    ];
    let mut all: Vec<TestFile> = generated
        .iter()
        .chain(&tests)
        .chain(&source)
        .map(|p| file(p))
        .collect();
    all.reverse();
    let mut expected: Vec<&str> = source.to_vec();
    expected.extend(&tests[..3]);
    expected.extend([
        "src/__snapshots__/app.ts",
        "src/api.generated.ts",
        "src/app.test.ts.snap",
    ]);
    expected.extend(&tests[3..]);
    expected.extend(&generated[..5]);
    assert_eq!(order(all), expected);
}

#[test]
fn lockfiles_go_after_source() {
    for lockfile in [
        "bun.lock",
        "deno.lock",
        "npm-shrinkwrap.json",
        "poetry.lock",
        "Pipfile.lock",
        "flake.lock",
    ] {
        assert_eq!(
            order(vec![
                file(lockfile),
                file("package.json"),
                file("src/index.ts")
            ]),
            ["package.json", "src/index.ts", lockfile]
        );
    }
}

#[test]
fn keeps_both_entries_of_a_path_that_changed_type() {
    let deleted = TestFile {
        deletions: vec!["# Agents".into()],
        ..file("AGENTS.md")
    };
    let added = with("AGENTS.md", &["CLAUDE.md"]);
    assert_eq!(
        order_files(vec![file("CLAUDE.md"), deleted.clone(), added.clone()]),
        vec![deleted, added, file("CLAUDE.md")]
    );
}

#[test]
fn pulls_a_test_listed_last_into_its_directory() {
    assert_eq!(
        order(vec![
            file("server/device/Host.ts"),
            file("web/settings.ts"),
            file("server/ws.ts"),
            file("server/device/Host.test.ts"),
            file("web/settings.test.ts"),
        ]),
        [
            "server/device/Host.ts",
            "server/device/Host.test.ts",
            "server/ws.ts",
            "web/settings.ts",
            "web/settings.test.ts",
        ]
    );
}

#[test]
fn resolves_a_specifier_that_climbs_out() {
    assert_eq!(
        order(vec![
            with("src/ui/a.ts", &["import { b } from \"../lib/b\";"]),
            file("src/lib/b.ts")
        ]),
        ["src/lib/b.ts", "src/ui/a.ts"]
    );
    assert_eq!(
        order(vec![
            with("a.ts", &["import { z } from \"../z\";"]),
            file("z.ts")
        ]),
        ["a.ts", "z.ts"]
    );
}

#[test]
fn resolves_a_directory_to_its_index() {
    assert_eq!(
        order(vec![
            with("src/a.ts", &["import { b } from \"./lib\";"]),
            file("src/lib/index.ts")
        ]),
        ["src/lib/index.ts", "src/a.ts"]
    );
    assert_eq!(
        order(vec![
            with("a/app.ts", &["import { x } from \"..\";"]),
            file("index.ts")
        ]),
        ["index.ts", "a/app.ts"]
    );
    assert_eq!(
        order(vec![
            with("app.ts", &["import { x } from \".\";"]),
            file("index.ts")
        ]),
        ["index.ts", "app.ts"]
    );
}

#[test]
fn resolves_mts_and_cts_modules() {
    assert_eq!(
        order(vec![
            with("a.mts", &["import { z } from \"./z.mjs\";"]),
            file("z.mts")
        ]),
        ["z.mts", "a.mts"]
    );
    assert_eq!(
        order(vec![
            with("a.ts", &["import { z } from \"./z\";"]),
            file("z.cts")
        ]),
        ["z.cts", "a.ts"]
    );
}

#[test]
fn falls_back_to_the_last_segment() {
    assert_eq!(
        order(vec![
            with("src/a.ts", &["import { b } from \"~/lib/b\";"]),
            file("lib/b.ts")
        ]),
        ["lib/b.ts", "src/a.ts"]
    );
}

#[test]
fn no_basename_fallback_for_relative_specifiers() {
    assert_eq!(
        order(vec![
            with("src/a.ts", &["import \"./z\";"]),
            file("zzz/z.ts")
        ]),
        ["src/a.ts", "zzz/z.ts"]
    );
    assert_eq!(
        order(vec![
            with("src/sub/a.ts", &["import \"../z\";"]),
            file("zzz/z.ts")
        ]),
        ["src/sub/a.ts", "zzz/z.ts"]
    );
}

#[test]
fn falls_back_to_the_whole_dotted_module_name() {
    assert_eq!(
        order(vec![
            with("src/a.ts", &["import { b } from \"~/z/b.logic\";"]),
            file("z/b.logic.ts")
        ]),
        ["z/b.logic.ts", "src/a.ts"]
    );
    assert_eq!(
        order(vec![
            with("src/a.ts", &["import { b } from \"~/z/b.logic\";"]),
            file("z/b.logic.ts"),
            file("other/b.ts"),
        ]),
        ["other/b.ts", "z/b.logic.ts", "src/a.ts"]
    );
}

#[test]
fn ignores_an_ambiguous_last_segment() {
    assert_eq!(
        order(vec![
            with("src/a.ts", &["import { b } from \"~/somewhere/b\";"]),
            file("one/b.ts"),
            file("two/b.ts"),
        ]),
        ["one/b.ts", "src/a.ts", "two/b.ts"]
    );
}

#[test]
fn resolves_a_specifier_naming_an_extension() {
    assert_eq!(
        order(vec![
            with("src/a.ts", &["import { b } from \"./b.js\";"]),
            file("src/b.ts")
        ]),
        ["src/b.ts", "src/a.ts"]
    );
    assert_eq!(
        order(vec![
            with("a.js", &["import \"./z.mjs\";"]),
            file("z.mjs"),
            file("z.js")
        ]),
        ["z.js", "z.mjs", "a.js"]
    );
}

#[test]
fn strips_a_bundler_query_but_keeps_a_subpath_import() {
    assert_eq!(
        order(vec![
            with("src/a.js", &["import Worker from \"./z.js?worker\";"]),
            file("src/z.js")
        ]),
        ["src/z.js", "src/a.js"]
    );
    assert_eq!(
        order(vec![
            with("a.ts", &["import url from \"~/lib/b.logic?url\";"]),
            file("lib/b.logic.ts")
        ]),
        ["lib/b.logic.ts", "a.ts"]
    );
    assert_eq!(
        order(vec![
            with("src/a.ts", &["import { z } from \"#internal/z\";"]),
            file("src/z.ts")
        ]),
        ["src/z.ts", "src/a.ts"]
    );
}

#[test]
fn reads_require_and_bare_imports() {
    assert_eq!(
        order(vec![
            with(
                "src/a.ts",
                &["const b = require(\"./b\");", "import \"./c\";"]
            ),
            file("src/b.ts"),
            file("src/c.ts"),
        ]),
        ["src/b.ts", "src/c.ts", "src/a.ts"]
    );
}

#[test]
fn falls_back_to_path_order_inside_a_cycle() {
    assert_eq!(
        order(vec![
            with("src/b.ts", &["import { a } from \"./a\";"]),
            with("src/a.ts", &["import { b } from \"./b\";"]),
        ]),
        ["src/a.ts", "src/b.ts"]
    );
}

#[test]
fn matches_naive_topological_ordering_on_random_graphs() {
    fn naive(paths: &[String], imports: &HashMap<String, HashSet<String>>) -> Vec<String> {
        let mut remaining: HashSet<&String> = paths.iter().collect();
        let mut sorted: Vec<&String> = paths.iter().collect();
        sorted.sort_by(|a, b| locale_compare(a, b));
        let mut ordered = Vec::new();
        while !remaining.is_empty() {
            let candidates: Vec<&String> = sorted
                .iter()
                .copied()
                .filter(|p| remaining.contains(p))
                .collect();
            let next = candidates
                .iter()
                .copied()
                .find(|p| imports[*p].iter().all(|d| !remaining.contains(d)))
                .unwrap_or(candidates[0]);
            remaining.remove(next);
            ordered.push(next.clone());
        }
        ordered
    }

    let mut seed: u32 = 0x5eed1234;
    let mut next_rand = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(seed) / 4_294_967_296.0
    };
    for trial in 0..30 {
        let count = 4 + (trial % 15);
        let paths: Vec<String> = (0..count).map(|i| format!("src/f{i:02}.ts")).collect();
        let edge = match trial % 3 {
            0 => 0.12,
            1 => 0.3,
            _ => 0.55,
        };
        let mut imports = HashMap::new();
        let mut files = Vec::new();
        for index in 0..count {
            let mut deps = HashSet::new();
            let mut lines = Vec::new();
            for (target, path) in paths.iter().enumerate() {
                if target == index {
                    continue;
                }
                if next_rand() < edge {
                    deps.insert(path.clone());
                    lines.push(format!("import \"./f{target:02}\";"));
                }
            }
            imports.insert(paths[index].clone(), deps);
            files.push(TestFile {
                additions: lines,
                ..file(&paths[index])
            });
        }
        assert_eq!(order(files), naive(&paths, &imports), "trial {trial}");
    }
}

#[test]
fn keeps_tiers_apart_and_orders_tests_by_their_source() {
    assert_eq!(
        order(vec![
            file("pnpm-lock.yaml"),
            file("src/a.test.ts"),
            file("src/__tests__/b.ts"),
            with("src/a.ts", &["import { b } from \"./b\";"]),
            file("src/b.ts"),
            file("dist/a.js"),
        ]),
        [
            "src/b.ts",
            "src/a.ts",
            "src/__tests__/b.ts",
            "src/a.test.ts",
            "dist/a.js",
            "pnpm-lock.yaml",
        ]
    );
}

#[test]
fn orders_tests_by_the_source_beside_them() {
    assert_eq!(
        order(vec![
            file("pkg-a/src/index.ts"),
            file("pkg-a/src/utils.ts"),
            with("pkg-b/src/index.ts", &["import { u } from \"./utils\";"]),
            file("pkg-b/src/utils.ts"),
            file("pkg-b/src/index.test.ts"),
            file("pkg-b/src/utils.test.ts"),
        ]),
        [
            "pkg-a/src/index.ts",
            "pkg-a/src/utils.ts",
            "pkg-b/src/utils.ts",
            "pkg-b/src/index.ts",
            "pkg-b/src/utils.test.ts",
            "pkg-b/src/index.test.ts",
        ]
    );
}

#[test]
fn prefers_the_source_beside_a_dotted_test() {
    assert_eq!(
        order(vec![
            file("y/a.logic.ts"),
            with("z/a.ts", &["import { b } from \"./b\";"]),
            file("z/b.ts"),
            file("z/a.logic.test.ts"),
            file("z/b.test.ts"),
        ]),
        [
            "y/a.logic.ts",
            "z/b.ts",
            "z/a.ts",
            "z/b.test.ts",
            "z/a.logic.test.ts"
        ]
    );
}

#[test]
fn a_test_without_its_source_goes_last() {
    assert_eq!(
        order(vec![
            file("src/orphan.spec.ts"),
            file("src/a.test.ts"),
            file("src/a.ts")
        ]),
        ["src/a.ts", "src/a.test.ts", "src/orphan.spec.ts"]
    );
}

#[test]
fn pairs_a_test_with_the_source_carrying_its_dotted_suffix() {
    assert_eq!(
        order(vec![
            file("src/c.browser.test.tsx"),
            file("src/b.test.ts"),
            file("src/a.logic.test.ts"),
            file("src/c.tsx"),
            file("src/b.ts"),
            file("src/a.logic.ts"),
        ]),
        [
            "src/a.logic.ts",
            "src/b.ts",
            "src/c.tsx",
            "src/a.logic.test.ts",
            "src/b.test.ts",
            "src/c.browser.test.tsx",
        ]
    );
}

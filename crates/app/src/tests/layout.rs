//! The layout guard (RFC 039): tests stay apart from the code, in one place, by one rule.
//!
//! The project rule is `some_mod.rs` + `some_mod/tests.rs` (and `some_mod/tests/<topic>.rs` when
//! `tests.rs` grows), the crate-wide suites in `src/tests/`, the integration tests in
//! `crates/*/tests/`. RFC 017 brought the code into line and it drifted; this test makes it fail
//! when it drifts again. It reads `crates/*/src` and `crates/*/tests` and fails, naming each path,
//! when:
//! 1. a file name ends `_tests.rs` or is `test_support.rs`, or a folder name ends `_tests`;
//! 2. a file outside the test tree has a `#[test]`, or a `#[cfg(test)]` that is not directly
//!    followed by `mod tests;` (comments and strings are not code: the project's lexer tells them
//!    apart);
//! 3. a `.rs` file in a test tree is over 500 lines.
//!
//! The test tree of a crate is every file under its `tests/` folder and, in `src/`, what the shared
//! rule of `text_guard::sources` calls test code (a folder `tests`, a file `tests.rs`). There is no
//! list of exceptions: a place that trips the guard is moved, not listed.

use std::path::{Path, PathBuf};

use super::text_guard::lexer::scan;
use super::text_guard::sources::is_test_path;

/// A test file longer than this is split by topic (the project rule says "over 500: split").
const MAX_TEST_FILE_LINES: usize = 500;

/// What is wrong with the name of `relative` (a path inside a source or test folder), if anything.
/// `is_dir` says whether it is a folder.
fn name_problem(relative: &Path, is_dir: bool) -> Option<String> {
    let names: Vec<&str> = relative.iter().filter_map(|n| n.to_str()).collect();
    let (last, folders) = names.split_last()?;
    if let Some(folder) = folders.iter().find(|n| n.ends_with("_tests")) {
        return Some(format!("a folder named `{folder}` (the name is `tests`)"));
    }
    if is_dir && last.ends_with("_tests") {
        return Some(format!("a folder named `{last}` (the name is `tests`)"));
    }
    if !is_dir && (last.ends_with("_tests.rs") || *last == "test_support.rs") {
        return Some(format!(
            "a file named `{last}` (the name is `tests.rs`, or `tests/<topic>.rs`)"
        ));
    }
    None
}

/// The test attributes of `src` that do not belong in a production file: every `#[test]`, and every
/// `#[cfg(test)]` that is not directly followed by `mod tests;` (with an optional visibility).
fn test_items_in_production(src: &str) -> Vec<String> {
    let code: String = scan(src)
        .code
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let mut found = Vec::new();
    if code.contains("#[test]") {
        found.push(format!("{} `#[test]`", code.matches("#[test]").count()));
    }
    for (at, attr) in code.match_indices("#[cfg(test)]") {
        let mut after = &code[at + attr.len()..];
        if after.starts_with("pub(") {
            after = after.split_once(')').map_or(after, |(_, rest)| rest);
        } else if let Some(rest) = after.strip_prefix("pub") {
            after = rest;
        }
        if !after.starts_with("modtests;") {
            let shown: String = code[at..].chars().take(40).collect();
            found.push(format!(
                "`{shown}…`: a `#[cfg(test)]` that is not `mod tests;`"
            ));
        }
    }
    found
}

/// Is `text` longer than the limit?
fn too_long(text: &str) -> Option<usize> {
    let lines = text.lines().count();
    (lines > MAX_TEST_FILE_LINES).then_some(lines)
}

/// Every entry under `root` as `(relative path, is a folder)`.
fn entries(root: &Path) -> Vec<(PathBuf, bool)> {
    fn walk(root: &Path, relative: &Path, out: &mut Vec<(PathBuf, bool)>) {
        let Ok(read) = std::fs::read_dir(root.join(relative)) else {
            return;
        };
        for entry in read {
            let relative = relative.join(entry.expect("an entry").file_name());
            let is_dir = root.join(&relative).is_dir();
            out.push((relative.clone(), is_dir));
            if is_dir {
                walk(root, &relative, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, Path::new(""), &mut out);
    out.sort();
    out
}

/// All the problems of the tree under `crates_dir` (`crates/*/src` and `crates/*/tests`), one line
/// each, naming the path.
fn problems(crates_dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut crates: Vec<PathBuf> = std::fs::read_dir(crates_dir)
        .expect("the crates folder")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.is_dir())
        .collect();
    crates.sort();
    for krate in crates {
        for (folder, whole_folder_is_tests) in [("src", false), ("tests", true)] {
            let root = krate.join(folder);
            for (relative, is_dir) in entries(&root) {
                let shown = format!(
                    "crates/{}/{folder}/{}",
                    krate.file_name().and_then(|n| n.to_str()).unwrap_or("?"),
                    relative.display()
                );
                if let Some(problem) = name_problem(&relative, is_dir) {
                    found.push(format!("{shown}: {problem}"));
                }
                if is_dir || relative.extension().is_none_or(|e| e != "rs") {
                    continue;
                }
                let text = std::fs::read_to_string(root.join(&relative)).expect("a source file");
                if whole_folder_is_tests || is_test_path(&relative) {
                    if let Some(lines) = too_long(&text) {
                        found.push(format!(
                            "{shown}: {lines} lines in a test file (over {MAX_TEST_FILE_LINES}: split it by topic)"
                        ));
                    }
                } else {
                    for item in test_items_in_production(&text) {
                        found.push(format!("{shown}: {item} in a file outside the test tree"));
                    }
                }
            }
        }
    }
    found
}

/// The real tree. If this fails, move the file (or the test); there is no list of exceptions.
#[test]
fn the_tests_are_where_the_project_rule_puts_them() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let found = problems(&crates);
    assert!(
        found.is_empty(),
        "tests are not laid out as RFC 039 says:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_name_that_does_not_follow_the_layout_is_reported() {
    let file = |p: &str| name_problem(Path::new(p), false);
    let folder = |p: &str| name_problem(Path::new(p), true);
    assert!(file("app/x_tests.rs").is_some(), "a file ending _tests.rs");
    assert!(file("app/test_support.rs").is_some(), "test_support.rs");
    assert!(
        folder("app/ui_layout_tests").is_some(),
        "a folder ending _tests"
    );
    assert!(
        file("ui_layout_tests/overflow.rs").is_some(),
        "a file inside a folder ending _tests"
    );
    for fine in [
        "app/tests.rs",
        "app/tests/job.rs",
        "contests.rs",
        "latest/e.rs",
        "app/toast.rs",
    ] {
        assert!(file(fine).is_none(), "{fine} follows the layout");
    }
    assert!(folder("app/tests").is_none() && folder("latest").is_none());
}

#[test]
fn a_test_in_a_production_file_is_reported() {
    let inline = "pub fn f() {}\n\n#[test]\nfn works() { assert!(true); }\n";
    assert_eq!(
        test_items_in_production(inline).len(),
        1,
        "an inline #[test]"
    );
    let inline_mod = "#[cfg(test)]\nmod checks {\n    #[test]\n    fn t() {}\n}\n";
    assert_eq!(
        test_items_in_production(inline_mod).len(),
        2,
        "an inline test module: its attribute and its #[test]"
    );
    let test_use = "#[cfg(test)]\nuse std::path::PathBuf;\n";
    assert_eq!(
        test_items_in_production(test_use).len(),
        1,
        "a #[cfg(test)] use"
    );
    let test_fn = "#[cfg(test)]\npub(crate) fn update_for_test() {}\n";
    assert_eq!(
        test_items_in_production(test_fn).len(),
        1,
        "a #[cfg(test)] fn"
    );
    for fine in [
        "#[cfg(test)]\nmod tests;\n",
        "#[cfg(test)]\npub(crate) mod tests;\n",
        "#[cfg(test)]\n  mod  tests ;\n",
        "// #[test] in a comment\nlet s = \"#[cfg(test)] in a string\";\n",
        "/* #[cfg(test)]\nuse x; */\nfn f() {}\n",
    ] {
        assert!(
            test_items_in_production(fine).is_empty(),
            "not a test item: {fine:?}"
        );
    }
}

#[test]
fn a_test_file_over_the_limit_is_reported() {
    let lines = |n: usize| "// a line\n".repeat(n);
    assert_eq!(too_long(&lines(501)), Some(501));
    assert_eq!(too_long(&lines(500)), None);
    assert_eq!(too_long(""), None);
}

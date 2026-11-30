//! Which files are test code, and the walk over a source folder that leaves them out (RFC 039, T1).
//!
//! Both source guards (`hardcoded_literals`, `unused_keys`) read the application's production
//! sources and must not read test code: a literal in a test is not interface text, and a message key
//! named only in a test must not count as used. They used to keep one copy of this rule each; this is
//! the one place. `is_test_path` looks at a path **relative to the folder that is walked**, so a
//! checkout that happens to live under a folder called `tests` is not mistaken for test code.

use std::path::{Component, Path, PathBuf};

/// Is `path` (relative to the walked folder) test code?
///
/// Test code is: any folder named `tests`, or a file named `tests.rs` (the layout of RFC 039:
/// `some_mod/tests.rs` and `some_mod/tests/<topic>.rs`). **Transitional, until the moves are done
/// (T3 removes them):** also a folder named `ui_layout_tests` or ending `_tests`, and a file ending
/// `_tests.rs` or named `test_support.rs`. Names that merely contain `test` (`contests.rs`,
/// `latest/`) are production.
pub(super) fn is_test_path(path: &Path) -> bool {
    let names: Vec<&str> = path
        .components()
        .filter_map(|c| match c {
            Component::Normal(name) => name.to_str(),
            _ => None,
        })
        .collect();
    let Some((file, folders)) = names.split_last() else {
        return false;
    };
    let test_folder =
        |name: &&str| *name == "tests" || *name == "ui_layout_tests" || name.ends_with("_tests");
    folders.iter().any(test_folder)
        || test_folder(file)
        || *file == "tests.rs"
        || file.ends_with("_tests.rs")
        || *file == "test_support.rs"
}

/// Every `.rs` file under `root` that is not test code, sorted. A test folder is not entered.
pub(in crate::tests) fn rust_sources(root: &Path) -> Vec<PathBuf> {
    fn walk(root: &Path, relative: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(root.join(relative)).expect("read a source folder") {
            let relative = relative.join(entry.expect("an entry").file_name());
            if is_test_path(&relative) {
                continue;
            }
            let path = root.join(&relative);
            if path.is_dir() {
                walk(root, &relative, out);
            } else if relative.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, Path::new(""), &mut out);
    out.sort();
    out
}

/// Is `path` under `root`, and then what is it relative to `root`?
pub(super) fn relative_to<'a>(path: &'a Path, roots: &[&Path]) -> Option<&'a Path> {
    roots.iter().find_map(|root| path.strip_prefix(root).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test code in the layout the tests have today.
    const TEST_PATHS_NOW: [&str; 5] = [
        "app/job_tests.rs",
        "ui_layout_tests/overflow.rs",
        "app/test_support.rs",
        "task_queue/tests.rs",
        "app/tests.rs",
    ];

    /// Test code in the layout RFC 039 moves it to: ordinary file names under a folder `tests`.
    const TEST_PATHS_AFTER_THE_MOVES: [&str; 4] = [
        "app/tests/job.rs",
        "app/tests/support.rs",
        "tests/ui_layout/overflow.rs",
        "tests/text_guard/lexer.rs",
    ];

    /// Another module's tests, one level deeper.
    const TEST_PATHS_NESTED: [&str; 1] = ["task_queue/tests/zip.rs"];

    /// Production code, including names that merely contain `test`.
    const PRODUCTION_PATHS: [&str; 6] = [
        "app/toast.rs",
        "app/saved_path.rs",
        "ui/drop_zone.rs",
        "app/update/download.rs",
        "contests.rs",
        "latest/mod.rs",
    ];

    #[test]
    fn the_table_of_paths_is_classified_as_expected() {
        let mut wrong = Vec::new();
        for (paths, want) in [
            (&TEST_PATHS_NOW[..], true),
            (&TEST_PATHS_AFTER_THE_MOVES[..], true),
            (&TEST_PATHS_NESTED[..], true),
            (&PRODUCTION_PATHS[..], false),
        ] {
            for path in paths {
                if is_test_path(Path::new(path)) != want {
                    wrong.push(format!("{path}: want test code = {want}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}

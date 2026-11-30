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
/// Test code is: any folder named `tests`, or a file named `tests.rs`: the layout of RFC 039,
/// `some_mod/tests.rs` and `some_mod/tests/<topic>.rs`, and `src/tests/` for the crate-wide suites.
/// Nothing else is: a name that merely contains `test` (`contests.rs`, `latest/`) is production, and
/// so is one that ends `_tests.rs` (the layout guard, `tests/layout.rs`, forbids that name).
pub(in crate::tests) fn is_test_path(path: &Path) -> bool {
    path.components()
        .any(|c| matches!(c, Component::Normal(name) if name == "tests"))
        || path.file_name().is_some_and(|name| name == "tests.rs")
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

/// The paths of `relative` (relative to a walked folder) that **no walk of production sources may
/// return**, judged by literal names and not by [`is_test_path`] (so that the check still sees a
/// rule that has stopped working): a folder named `tests` or ending `_tests`, a file `tests.rs` or
/// ending `_tests.rs`, `test_support.rs`, and the two known test files `app/tests.rs` and
/// `app/tests/support.rs`.
pub(super) fn literal_test_paths(relative: &[&Path]) -> Vec<String> {
    relative
        .iter()
        .filter(|path| {
            let names: Vec<&str> = path.iter().filter_map(|n| n.to_str()).collect();
            names.iter().any(|n| *n == "tests" || n.ends_with("_tests"))
                || names.last().is_some_and(|f| {
                    *f == "tests.rs" || *f == "test_support.rs" || f.ends_with("_tests.rs")
                })
                || path.ends_with("app/tests.rs")
                || path.ends_with("app/tests/support.rs")
        })
        .map(|path| path.display().to_string())
        .collect()
}

/// Is `path` under `root`, and then what is it relative to `root`?
pub(super) fn relative_to<'a>(path: &'a Path, roots: &[&Path]) -> Option<&'a Path> {
    roots.iter().find_map(|root| path.strip_prefix(root).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test code: a folder `tests` at any depth, or a file `tests.rs`.
    const TEST_PATHS: [&str; 9] = [
        "app/tests.rs",
        "app/tests/job.rs",
        "app/tests/support.rs",
        "app/tests/job/dialogs.rs",
        "tests.rs",
        "tests/ui_layout/overflow.rs",
        "tests/text_guard/lexer.rs",
        "task_queue/tests/zip_integrity.rs",
        "task_queue/tests.rs",
    ];

    /// Production code, including names that merely contain `test`, and the **old** test names: they
    /// are not special to this rule any more (the layout guard forbids them).
    const PRODUCTION_PATHS: [&str; 9] = [
        "app/toast.rs",
        "app/saved_path.rs",
        "ui/drop_zone.rs",
        "app/update/download.rs",
        "contests.rs",
        "latest/mod.rs",
        "app/job_tests.rs",
        "ui_layout_tests/overflow.rs",
        "app/test_support.rs",
    ];

    #[test]
    fn the_table_of_paths_is_classified_as_expected() {
        let mut wrong = Vec::new();
        for (paths, want) in [(&TEST_PATHS[..], true), (&PRODUCTION_PATHS[..], false)] {
            for path in paths {
                if is_test_path(Path::new(path)) != want {
                    wrong.push(format!("{path}: want test code = {want}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// A real folder (made under the system temp folder, removed at the end), walked by the real
    /// `rust_sources`: only the production files come back.
    #[test]
    fn the_walk_of_a_real_folder_returns_production_files_only() {
        struct Folder(PathBuf);
        impl Drop for Folder {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("the clock is after 1970")
            .as_nanos();
        let root = Folder(
            std::env::temp_dir().join(format!("logolig-sources-{}-{unique}", std::process::id())),
        );
        for file in [
            "a.rs",
            "tests/b.rs",
            "tests.rs",
            "c/tests/d.rs",
            "contests.rs",
            "latest/e.rs",
        ] {
            let path = root.0.join(file);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("make a folder");
            std::fs::write(&path, "// a file\n").expect("write a file");
        }
        let found: Vec<String> = rust_sources(&root.0)
            .iter()
            .map(|p| {
                p.strip_prefix(&root.0)
                    .expect("under the folder")
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        assert_eq!(found, ["a.rs", "contests.rs", "latest/e.rs"]);
    }
}

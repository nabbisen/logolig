# Developer Handoff — RFC 039, job T2: the tests of `app/` and `task_queue/` move to `tests.rs` + `tests/`

Role and rules as always (commits on `main`, gates chained with `&&` and their exit status tested before commit and push, `git log origin/main..` before every push, wait for CI on each commit, relative `cd`, no tags, no force-push). Governing RFC: [RFC 039](../../accepted/039-test-layout-conformance.md). Review of T1: `.git-exclude/reviewed/rfc-039-t1-guards-review-2026-11-30.md` (approved; the shared rule now recognises the new layout, so a moved file stays outside both guards). **A move, not a rewrite:** no test is added, removed, renamed (the function names), re-ordered inside a file, or changed in meaning. No version change, no release, no real-window run.

## Before you start (evidence, saved to your scratch folder, not committed)
1. `cargo test --workspace --locked -- --list` on the current head, sorted (the **before** list of test names with their module paths); the total (**539**).
2. The two guard file lists as in T1 (`sources()` and `code_files()`), **before**.
3. Per file to be moved, the number of `#[test]` functions (`grep -c '#\[test\]'`).

## Work (three commits, each green and pushed before the next; wait for CI each time)
**Commit A, pure moves (`git mv`, so that `git diff -M` shows renames).** In `crates/app/src/app/`:
- `X_tests.rs` becomes `tests/X.rs` for these fourteen: `error_toast_title`, `format_note`, `input`, `interface_size`, `job`, `manifest_input`, `rejected_file`, `result`, `saved_path`, `settings`, `shortcuts`, `system_theme`, `toast_hold`, `toast_lifetime`; `test_support.rs` becomes `tests/support.rs`.
- New `app/tests.rs`: `use super::*;` and **the test-only `use` block and test-only items that today sit in `app.rs`** (the `#[cfg(test)] use logolig::{…}`, `persist::snapshot_persisted`, `snora::Toast`, `std::{path::PathBuf, time::Instant}`, `toast::{…}` lines, the `#[cfg(test)]` re-export of `min_window_size`, and `update_for_test`), then `mod` lines for the fifteen files (declared once each; `support` is the shared helper module).
- `app.rs` ends with **one** `#[cfg(test)] mod tests;` and nothing else test-related. A child module sees the private items of its ancestors, and a `use super::*;` in a topic file sees the imports of `app/tests.rs`, so the topic files' own `use super::*;` lines stay as they are. What does change: `super::test_support::…` becomes `super::support::…`; a nested `super::super::saved_path::…` gets one more `super`; the compiler lists every case.
- Crate-level suites (`ui_layout_tests`, `text_guard_tests`) reach `crate::app::test_support::…` and `update_for_test` today. They stay where they are in this job, so they now name `crate::app::tests::support::…` and `crate::app::tests::update_for_test`. Make `tests` and `support` `pub(crate)` **only as far as those paths need**, and list in your report every visibility you widened and why. A `#[cfg(test)]` module cannot leak into a release build; say so only if you checked it (`cargo build --release` has no `tests` symbol).
- Commit A changes **no line of any moved file except `use`/`mod` paths and the file's own header comment** if it names its old path. Check and report with the exact command and its output (for example `git diff -M -U0 HEAD~1 HEAD -- crates/app/src/app | grep '^[+-]' | grep -v '^[+-]\{3\}'`, every remaining line a `use`, `mod` or comment line).

**Commit B, split `tests/job.rs` (629 lines).** `tests/job.rs` becomes the parent that declares `tests/job/<part>.rs` submodules, cut at the file's own section boundaries by topic; each part is **under 500 lines, 300 or less where a split is natural**; shared helpers in the file go to the part that owns them or to `support.rs` if two parts need them. The test bodies are not edited; the moves are line ranges, and you show that the multiset of `#[test]` function names in the parts equals the one in the old file.

**Commit C, `task_queue/`.** `task_queue.rs` ends with one `#[cfg(test)] mod tests;`; `task_queue/tests.rs` declares `mod blocking; mod zip; mod zip_time;` and keeps its own tests (or moves them to a topic file if it is large: report its size); `blocking_tests.rs`, `zip_tests.rs`, `zip_time_tests.rs` become `tests/{blocking,zip,zip_time}.rs`. Same rules as commit A.

## Evidence after (all in the report)
- Test names: the **after** list; the **last segments** (function names) as sorted multisets equal the before list's (show the empty `diff`); the total is **539**; per moved file the `#[test]` count is unchanged (the job split is shown by the sum over its parts).
- The two guard lists (`sources()`, `code_files()`) after commit C: identical to before (empty `diff`; 50 and 85 lines, as in T1). The T1 controls and the table test pass unchanged.
- `grep -n 'cfg(test)' crates/app/src/app.rs crates/app/src/task_queue.rs` shows **only** the `mod tests;` line in each.
- No file in `crates/app/src/app/` or `crates/app/src/task_queue/` ends in `_tests.rs`, and none is named `test_support.rs`.
- Gates (fmt, clippy `-D warnings`, tests with `--no-fail-fast`, MSRV check, `cargo audit`, doc), CI green on **each** commit.

## Prohibited
Changing any test's body, name or assertion; adding or removing a test; moving `ui_layout_tests`, `text_guard_tests` or `crates/i18n/tests/i18n.rs` (T3); touching `crates/core/tests/`; widening any visibility beyond what a path needs; `#[allow]`; new dependencies; edits to `rfcs/` (the architect writes them) or to live documents (T3); version changes, tags, releases, publishing; a real-window run.

## Delivery
`.git-exclude/review-request/rfc-039-t2-moves/README.md` (report only its path): commits and CI, gates, the before/after evidence above, the visibilities widened, anything the compiler surprised you with.

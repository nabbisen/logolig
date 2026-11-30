# RFC 039 — Test layout conformance (tests apart from the code, in one place, by one rule)

**Status.** Accepted; the owner asked for this RFC and its handoff on 2026-11-30. T1, T2 and T3 done and reviewed 2026-11-30 (544 tests; Windows 533, run 46361929980). Moves to `done/` with the 1.31.0 candidate.
**Priority.** P3 (maintenance; no change a user can see)
**Target version.** 1.31.0 (may land earlier; it touches no tag Flathub builds from)
**Touches.** `crates/app/src/` (`app/`, `task_queue/`, `main.rs`, `ui_layout_tests*`, `text_guard_tests*`), `crates/i18n/tests/i18n.rs`, live documents that name test paths. No production behaviour, no public API, no dependency, no version.

## Rule (already adopted)

The project rule (`project-instructions-rust.md`, applied by RFC 017) is: tests are separate from the implementation, as `some_mod.rs` + `some_mod/tests.rs`; when `tests.rs` is too large its contents move to submodules under `some_mod/tests/`; **the same size rule applies to files in `tests/`** (over about 300 lines: consider splitting; over 500: split). A `#[test]` module inside `some_mod.rs` is "Bad". RFC 017 brought the code into line. This RFC finds that it has drifted since, and adds what RFC 017 lacked: a guard, so it cannot drift again unseen.

## Evidence (survey of 2026-11-30, all three crates)

What conforms: `core` and `i18n` have no inline tests; `core/src/services/flatten/tests.rs` and the integration tests under `crates/{core,i18n}/tests/` follow Cargo's convention; `portal`, `shortcuts`, `toast_time`, `window` each have one `tests.rs`. No `#[test]` function lives in a production file in any crate.

What does not:

| Finding | Where |
|---|---|
| **Fourteen `*_tests.rs` files and `test_support.rs` sit beside the code they test** (about 2,950 lines of tests in a folder of nine production files), each declared one by one in `app.rs`; there is no `app/tests.rs` | `crates/app/src/app/` |
| **Test-only code in a production file:** a block of `#[cfg(test)] use` lines (so that the tests can reach names through `use super::*`), a `#[cfg(test)]` re-export of `min_window_size`, and `update_for_test` | `crates/app/src/app.rs` |
| Three `*_tests.rs` files next to `tests.rs`, declared separately | `crates/app/src/task_queue/` |
| **Two whole-crate suites are declared from `main.rs`** under their own names (`text_guard_tests`, `ui_layout_tests`: a file plus a folder of 3 and 33 files) | `crates/app/src/main.rs` |
| **Test files over 500 lines:** `ui_layout_tests/support.rs` 829, `app/job_tests.rs` 629, `crates/i18n/tests/i18n.rs` 581 | as named |
| **The source guards recognise test files by their names** (a folder `ui_layout_tests` or ending `_tests`; a file ending `_tests.rs`, or `test_support.rs`, or `tests.rs`) | `text_guard_tests/hardcoded_literals.rs`, `text_guard_tests/unused_keys.rs` (each has its own copy of the walk) |

The last row is the reason this cannot be a plain move. A test file moved into a folder named `tests/` with an ordinary file name (`app/tests/job.rs`) matches **none** of those names. The guards would then read it as production source: `hardcoded_literals` would report string literals in tests, and `unused_keys` would count a message key used only in a test as used, so a dead key would stop being reported. The second is silent. A guard that quietly weakens is worse than a red one (the 1.30.0 lesson about CRLF).

Also noted, **not** in this RFC: two production files are over the 500-line target RFC 017 set (`crates/i18n/src/dictionary.rs` 539, `crates/core/src/services/exporter.rs` 501). Whether to split them is a separate decision.

## Decision

**One layout, one recognition rule, one guard.**

1. **Layout.**
   - A module with tests has `some_mod/tests.rs` (declared once, `#[cfg(test)] mod tests;`, the only `#[cfg(test)]` item in the production file). When the tests are many or large, `tests.rs` only declares submodules, and each topic is `some_mod/tests/<topic>.rs`. The `_tests` suffix is dropped (`format_note_tests.rs` becomes `app/tests/format_note.rs`).
   - **`app/`:** `app/tests.rs` + `app/tests/<topic>.rs`; `test_support.rs` becomes `app/tests/support.rs`. The test-only `use` block, `update_for_test` and the test-only re-export leave `app.rs` and live in `app/tests.rs` (or `support.rs`); a child module may use its ancestors' private items, so no visibility is widened to make this work except where the compiler requires it, and each such case is named in the report.
   - **`task_queue/`:** `task_queue/tests.rs` + `task_queue/tests/{blocking,zip,zip_time}.rs`.
   - **Whole-crate suites:** `src/tests.rs` declares them; `main.rs` keeps one `#[cfg(test)] mod tests;`. `text_guard_tests` becomes `src/tests/text_guard/`, `ui_layout_tests` becomes `src/tests/ui_layout/`.
   - **Files over 500 lines** are split by topic (aim for 300 or less where a split is natural): `ui_layout/support.rs`, `app/tests/job.rs`; `crates/i18n/tests/i18n.rs` becomes `crates/i18n/tests/i18n/main.rs` plus topic files, so that it stays **one** integration test binary named `i18n`. `crates/core/tests/` stays flat (Cargo's convention; every file there is under 500 lines).
2. **Recognition (the guards).** One shared function, used by both guards, decides whether a path is test code: a directory named `tests`, or a file named `tests.rs`. No suffix rule remains. It is covered by a table test (old and new layout paths) and by two controls on the real tree: the walk **includes** known production files (`app/toast.rs`, `ui/drop_zone.rs`, and for `unused_keys` also a file of `core/src`), and **excludes** every path with a `tests` component. During the move (T1 to T2) the old names are still recognised; T3 removes them.
3. **Guard against drift (new, T3).** A test that scans `crates/*/src` and `crates/*/tests` and fails when: a file name ends `_tests.rs`; a folder name ends `_tests`; a `#[cfg(test)]` item other than `mod tests;` appears in a production file; a `#[test]` appears in a production file; a test file is over 500 lines. It has its own red-first self-test on synthetic paths and text.

## Not in scope

Changing any test's meaning, assertion or name beyond its module path; weakening or deleting a test; the 500-line size of production files; `crates/core/tests/` layout; new dependencies, features, `#[allow]`; any behaviour of the application.

## Acceptance

- **No test is lost, changed or weakened.** The set of test function names (last segment) before and after is identical, and the totals stay 536 on Linux and 525 on Windows (plus the tests T1 and T3 add, each named in its report). Module paths change (`app::job_tests::x` becomes `app::tests::job::x`); that is expected and is the only difference the compiler's `--list` shows. A moved file's body changes only in `use` lines and module paths (check with `git diff -M`; anything else is named).
- **The guards scan what they scanned.** T1 prints the sorted list of files each guard scans, before and after the change of rule: identical. T2 and T3 repeat it after each move: the only differences are the new test-file paths being excluded, and none appears in the production list.
- **A red proof for the silent case** (T1): with the new layout paths in the table test and the old rule, the test fails; with the shared rule it passes. A moved test file that mentions a message key only in a test does not make `unused_keys` forget that the key is unused (shown with a temporary copy of a guard input, not committed).
- Gates green each commit: `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` (exit status tested); CI green on every commit, and the Windows package run unchanged at 525 tests on the next tag run.
- Live documents that name moved paths are updated (`README.md`, `ROADMAP.md` where it describes current layout, `crates/app/test-assets/fonts/README.md`, comments in `crates/app/src/ui/type_scale.rs` and the test files themselves); **completed RFCs and handoffs are records and are not edited** (RFC 000).

## Jobs (one at a time, each its own review)

| Job | Content |
|---|---|
| **T1** | The shared recognition rule for both guards, its table test and controls, on the current layout; before/after file lists. **Done and reviewed 2026-11-30** (539 tests; the scanned sets verified identical). [Handoff](../handoffs/039-test-layout-conformance/implementation-handoff-t1-guards.md). |
| **T2** | `app/` and `task_queue/` moved to `tests.rs` + `tests/`; `app.rs` loses its test-only code; `job` split. **Done and reviewed 2026-11-30** (539 tests, names equal as multisets). [Handoff](../handoffs/039-test-layout-conformance/implementation-handoff-t2-moves.md). |
| **T3** | **Done and reviewed 2026-11-30.** Whole-crate suites under `src/tests/`; `support.rs` and `i18n.rs` split; the old name rules removed from the guards; the layout guard; live documents. [Handoff](../handoffs/039-test-layout-conformance/implementation-handoff-t3-suites-splits-guard.md). |

T3 adds controls that do not call the rule they check (T1 and T2 reviews: the first ones re-applied the predicate and could not see it disappear).

# Developer Handoff — RFC 046, job S3: a stale rebuild answer, and Escape equal to Cancel

Role and rules as always (commits on `main`, gates chained with `&&` and their exit status tested before commit and push, the last line of each gate log read, `git log origin/main..` before every push, relative `cd`, wait for CI on each commit, a check skipped locally is not a pass, no tag, no release, no real-window run). S2 was reviewed and accepted 2026-12-19 (`.git-exclude/reviewed/rfc-046-s2-review-2026-12-19.md`) apart from the defect below. A small job.

## 1. Defect: a late rebuild answer is stamped with the newer file's path
`preview_rebuilt` (`app/update/load.rs`) builds the `PreviewCache` with the path of the **current** source, so `preview_built`'s check (`cache.source_path` against the current source) cannot see that the answer was made for an older file. Reachable through the Customize page while a file loads: algorithm X then back to Y during a load of B (source still A); B's answer carries the same algorithm, so `answered` starts no rebuild and **does not stop** the running one; the rebuild for A answers with the same job number and A's picture is kept for B.

**Fix both halves:**
- the rebuild's message carries **the path the request was made for** (the source's path when it started), and `preview_rebuilt` stamps that path, never the current one;
- a new source being applied (`answered` / `apply_ingested` on the SVG path; and the raster path through `IngestCompleted`) **stops a running rebuild** (`rebuild_stop`) and clears the slot.

**Red first**, before any change:
- the architect's probe as a test (it fails today): state with source `logo.svg`; set the source to `newer.svg`; deliver `PreviewRebuilt` for the request made for `logo.svg` with the current job and algorithm; assert `preview_cache` is `None`;
- the whole scenario through `update`: source A; start a load of B; `AlgorithmChanged(X)`, `AlgorithmChanged(Y)`; deliver B's `LoadFinished` with algorithm Y; assert the rebuild is stopped (`rebuild_stop` is `None`, its worker gone with a stand-in) and a late rebuild answer for A leaves `preview_cache` `None`;
- the same with a raster file B.

## 2. Escape is the keyboard's Cancel
Escape cancels on the Converting screen **whenever no toast is shown**, as the button does (including the phase in which only this program's own conversion of a raster file runs). Today it needs `load_stop.is_some()` (`app/update/nav.rs`, `EscapeOrBack`). A toast is still dismissed first. Change the tests that named the old rule (list each); look at the sentence for Esc on the Settings page and in `docs/src/ui-a11y.md` and change them only if no longer true.

## 3. Words
- `docs/src/development.md`, Releasing: one line saying the Windows workflow also runs the worker's pipe test on the release build (your own wording of the report).
- `docs/src/user-guide.md`: one sentence: options changed while a file is loading apply from the next file (the preview algorithm is the exception and follows at once). Check the Japanese user guide if the project has one, and do the same.

## 4. Only if trivial
The three Windows-check warnings (S1's `Died`/`BadAnswer` fields in the Windows test build; the old `runtime_dir`): clear them **without `#[allow]`**; if not trivial, leave them and say so.

## Evidence and gates
Mutations (each turns a test red, listed): the rebuild stamped with the current path again; a new source does not stop a running rebuild (SVG path); the same for the raster path; Esc needs a running worker again. Gates as in S2 (base 720 tests; fmt, clippy `-D warnings`, MSRV 1.90, audit 0 vulnerabilities and 10 warnings, doc, `check-rfcs.sh`, Windows check, CI green). After the runs, `pgrep -fa -- --svg-worker` and say it is empty.

## Prohibited
A new dependency; `unsafe`; `#[allow]`; a change to `crates/core` or `crates/i18n`; a log file; a real-window run; weakening a test; editing `rfcs/`, `ROADMAP.md`, release notes; version, tag, release.

## Delivery
`.git-exclude/review-request/rfc-046-s3/README.md` (report only its path): commits and CI, the red-first output, the mutations, the tests changed one by one, what you could not test.

# Developer Handoff — RFC 046, job S2: wire the screens to the worker (Cancel, the sentences, the load path)

Role and rules as always (commits on `main`, gates chained with `&&` and their exit status tested before commit and push, the last line of each gate log read, `git log origin/main..` before every push, relative `cd`, wait for CI on each commit, **a check skipped locally is not a pass**, no tag, no release, no real-window run). Governing RFC: [RFC 046](../../accepted/046-svg-work-in-a-stoppable-process.md). The machinery (job S1) is on `main` (`bf448f4`, `3806e71`; reviewed 2026-12-16: `.git-exclude/reviewed/rfc-046-s1-review-2026-12-16.md`). Your own S1 report's questions are answered below.

## What this job is
After this job a **SVG is read, analysed, previewed and converted in a worker that the user can cancel and that cannot run past 30 s or (Linux) 1 GiB**, and the user sees **one honest sentence** when it fails. A raster file behaves exactly as today. Nothing else about the program changes.

## Decisions (answers to your S1 questions)

1. **Load path.** `start_ingest` starts **one** request for the file's path: `Work { analyse: true, preview: Some(algorithm), convert: Some(plan) }`, and the screen goes to `Converting` at once (it already does). **One message, `LoadFinished(Finished)`.** Its handler:
   - drops a result whose job is not the newest (RFC 011) and drops `Failure::Cancelled` silently;
   - on a failure: the rules of today's `ingest_failed` (what `ingest_return` keeps comes back), with the sentence of decision 4 as the toast / the `fail` text;
   - on an answer for a **raster** (`ingested` only): exactly what `ingest_completed` does today, including launching the application's own preview and conversion tasks;
   - on an answer for an **SVG**: do what `ingest_completed` does to the state **without launching tasks**, then hand each part to the **existing handler**, in this order: analysis (`svg_analyzed`), previews (`preview_built`), conversion (`convert_completed`, which moves to `Result`). **Do not write a second copy of what those handlers do**; reuse them (split `ingest_completed` into "apply the ingested file" and "launch the tasks" if needed). The toast order of today (format note, non-square advisory, analysis advisory, transparency, …) must not change except where today's order was a race between parallel tasks; say which in the report.
   - a part that failed keeps today's meaning: a failed preview is a toast and nothing else; a failed conversion is `fail`.
2. **Preview rebuild** (`settings.rs`, the two sites): for an **SVG** source, one request `Source::Asset` with the asset in memory and `Work { preview: Some(algorithm), ..}`, answer `PreviewBuilt` through the existing handler; for a raster source the in-process task stays as it is.
3. **What the state keeps.** The `Stop` of the running load, and of a running rebuild, in `AppState` (not in the message). A newer file, or a newer rebuild, **stops the older request** (kill) and the job number also drops its stale answer. Loading a file stops a running rebuild. At most two workers at a time (a load and a rebuild); say so in `docs/src/architecture.md`.
4. **The sentences (decided by the architect; two new `MessageKey`s, EN and JA, in the existing places):**
   - **Complexity**, for `TooLong`, `TooMuchMemory`, `Died`:
     EN: "This SVG is too complex to convert. Simplify the drawing, or export it as a PNG and load that."
     JA: 「この SVG は複雑すぎるため、変換できませんでした。図形を単純にするか、PNG に書き出してから読み込んでください。」
   - **Could not run**, for `CouldNotStart`, `NoAnswer`, `BadAnswer`, `BadRequest`:
     EN: "The conversion could not be run. Try again, or export the drawing as a PNG and load that."
     JA: 「変換を実行できませんでした。もう一度試すか、PNG に書き出してから読み込んでください。」
   - `Work(e)` → the existing translation of `e`, unchanged. `Cancelled` → no sentence, no toast.
   - Why two: the first would blame the user's drawing for a fault of the program or the machine. The `{how}` text of `Died` / `CouldNotStart` / `BadAnswer` goes to the program's log only if the program has a log for such things (it has none: **do not add one**; do not show it).
   - All the guards that exist for text apply (parity EN/JA, the text guard, the Japanese line-break and width checks at 360 px). Look at both sentences in the headless pictures at 360 × 480 and at the default size, in both languages, and say what you saw.
5. **Cancel.**
   - A **Cancel button on the Converting screen, there from the first frame** (the label is a third new `MessageKey`: EN "Cancel", JA 「キャンセル」, unless the dictionary already has a suitable key: reuse it and say which). It is a real control: focusable, in the tab order, a11y name, the ring and the hand cursor as every other button (snora's, as the other screens use). Put it under the file name; do not move the spinner.
   - **Escape** cancels when the screen is `Converting` and a load is running and no toast is shown (a toast is dismissed first, as `EscapeOrBack` does today). Update the shortcut list text on the Settings page only if its sentence is no longer true.
   - On Cancel: `stop()`, then **restore what `ingest_return` keeps, with no toast and no message**. If nothing can be restored (the first file of the session, or the kept screen was `Converting`), go to the screen `fail` leaves the user on, with **no error text**. A test for each of these cases. A conversion of the previous file that was superseded is not resumed.
   - The headless picture of the Converting screen changes: show it, and say how many of the standard pictures changed (expected: only the Converting ones).
6. **Delete** the `#![cfg_attr(not(test), expect(dead_code))]` line in `worker.rs` (the build then tells you if anything of S1 is still unused: remove what stays unused, or say why not).
7. **The rustdoc note** on the `logolig` library's SVG entry points that parse or draw an SVG you did not write (the ones the worker calls: `services::ingest`'s SVG path, `services::svg::analyze`, `services::preview::build_preview`, `services::exporter::run_in_memory`; and `logolig`'s crate-level page): "Drawing an SVG you did not write can take unbounded time and memory (a few hundred bytes can ask for gigabytes), and this library does not bound it. If you accept such files, draw them in a process you can stop, with a time and a memory limit. `logolig-app` does so." Rustdoc only: no code in `crates/core` changes.
8. **The Windows workflow** (`windows-package.yml`): add a step that runs the integration test of the worker **on the release build**: `cargo test --release -p logolig-app --test worker_process` (the release binary of Windows is a GUI-subsystem program since B3; this shows that its piped standard input and output work). If it fails there, **stop and report** with the log; do not guess a fix. Also read `docs/src/development.md` (Releasing) and say if anything there needs a line.
9. **Injectable program and limits for tests.** The state holds the `Program` and the `Limits` it uses (production: `this_program()` and `standard()`); the tests of the state replace them (a stand-in worker, small limits). No environment variable, no global.
10. **The test file S1 left on resvg 0.50:** the memory test with `flood_svg` at 200 MiB stays valid today but depends on a shape that resvg 0.51 removes. Replace it with the **pattern-tile file** (the architect's probe, 246 bytes, 1.57 GB on resvg 0.50, 0.51 and `main`): `<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><pattern id="p" width="4000" height="4000" patternUnits="userSpaceOnUse"><rect width="4000" height="4000" fill="red"/></pattern><rect width="100" height="100" fill="url(#p)"/></svg>` with `Work { convert: Some(plan) }`, standard limits: it must end `TooMuchMemory` in about half a second (the architect's own probe did). Keep the flood test too as a second shape if it still takes more than the test limit; say what you did.

## Evidence, red first
Tests at the cheapest level (state-level tests of `update`, as the existing `app/tests/`; the real worker for two end-to-end ones). Show each new behaviour red **before** the change (the handler or the control missing), not only by mutation this time. State-level cases at least:
- a SVG load goes through one worker and ends in the same state as before (the existing tests of the load keep passing, changed only where they named the three tasks; list each change);
- a stale `LoadFinished` (newer job) changes nothing; a `Cancelled` one changes nothing;
- Cancel with and without something to restore; Escape with and without a toast; the button message;
- each `Failure` kind gives the right sentence and the right screen (TooLong, TooMuchMemory, Died → complexity; CouldNotStart, NoAnswer, BadAnswer, BadRequest → could not run; Work(e) → e's own text);
- a newer file stops the older request (its worker is gone); a newer rebuild stops the older one;
- a raster file never starts a worker for its conversion.
End-to-end (real worker): the pattern-tile file loaded through `update` ends on the previous screen with the complexity sentence, with the old result intact.
**Mutations** (each turns a test red, listed in the report): Cancel does not stop the worker; Cancel shows a toast; a stale answer is applied; `Died` shows the "could not run" sentence; a rebuild is not stopped by a new file; the raster path starts a worker; the preview part applied before the analysis changes the toast order.

## Gates
fmt, clippy `-D warnings`, tests `--no-fail-fast` (base 666), MSRV 1.90, `cargo audit` (0 vulnerabilities, 10 warnings), doc; CI green per commit; `scripts/check-rfcs.sh`; `cargo check --workspace --all-targets --target x86_64-pc-windows-gnu`. The architect starts the Windows workflow after the last commit **and** it runs on any push that changes its own file, so read its result for the commit that adds the step (`gh run list --workflow windows-package.yml`) and report it.

## Docs
`docs/src/architecture.md` (the load path now; two workers at most), the user guide where it says what happens with a file (the limits: 30 s, 1 GiB on Linux; **on Windows the time limit and Cancel only**: say it plainly, it is an accepted gap), `docs/src/ui-a11y.md` (the Cancel control, Escape on the Converting screen). No release notes, no ROADMAP, no `rfcs/` edits.

## Prohibited
A new dependency; `unsafe`; `#[allow]`; any change to `crates/core` except rustdoc and the `MessageKey`s with their translations in `crates/i18n`; a log file; a real-window run; weakening a test; leaving a worker process running after the tests (check with `pgrep` and say so); version, tag, release.

## Stop and ask (in the report, under "Decisions for the architect") if
- the existing handlers cannot be reused as said in decision 1 without changing what they do;
- Escape or Cancel cannot be done without a rule for toasts that differs from `EscapeOrBack`;
- a standard picture other than the Converting ones changes;
- adding a `MessageKey` breaks something beyond the dictionary and the guards.

## Delivery
`.git-exclude/review-request/rfc-046-s2/README.md` (report only its path): commits and CI, files, the red-first and mutation logs, the changed tests listed one by one, the pictures (before and after, counts), the toast order before and after, what you could not test (a real window, the Flatpak sandbox, Windows by hand), and questions for the candidate.

# Developer Handoff — RFC 045, job S3: take back the pre-scan; move the SVG analysis off the executor

Role and rules as always (commits on `main`, gates chained with `&&` and their exit status tested before commit and push, `git log origin/main..` before every push, relative `cd`, no tags, no force-push, no history rewrite; **wait for CI to be green on a commit before editing the next one's files**). Keep the fix you made to your gate script, and read the gate log's last line before each commit. Governing RFC: [RFC 045](../../accepted/045-svg-bounded-cost-of-embedded-content.md), "S2 result and S3"; the review of S2 is `.git-exclude/reviewed/rfc-045-s2-review-2026-12-08.md`. No version, tag, release, real-window run.

## Commit 1: revert the pre-scan
`git revert 29ba752` (a revert commit; nothing else reverted; `6ba7244` and `b0733c5` stay). The message says why in two lines: the pre-scan bounds only the naive shape, and its public error variant could not be removed in 1.x. Check afterwards and report: `grep -rn "SvgRepeatsPicture\|scan_repetition\|MAX_REPEATED_URL_BYTES"` finds nothing outside `rfcs/`; the two documents are as at `b0733c5`; the test count is **576**; the i18n tests pass.
Then, in the same commit or a second one as you prefer, **one honest sentence** in `docs/src/functional-spec.md` where the SVG limits are: these limits are for pictures; a very complex drawing can still take a long time or much memory, and closing the program stops it. **Do not claim that closing the window stops it unless you have shown it** (see below): if not shown, end the sentence after "memory".

## Commit 2: the analysis runs on the blocking pool
`analyze_svg_task` (`crates/app/src/task_queue.rs`) calls `analyze` inside an `async` block, so it occupies an executor worker; RFC 030 forbids this and `run_blocking` exists for it. Move it there. A failed task (a panic) yields `SvgReport::default()` for that path: no new message, no new text. A test in the way RFC 030's tests show the executor stays free (find them and follow them), red first; **no duration assertion without a margin of 100×**, prefer observing which thread or pool runs the work.

## Also, report only (no code change)
1. Does closing the window during a long conversion end the process? Read the code and iced's executor: is the runtime dropped on exit, and does it wait for blocking tasks? Say what you **know from the source**, and what only a real window can show (that check is in the 1.32.0 candidate pass).
2. A sentence for the release notes, in plain words: what Logolig now refuses in an SVG (pictures that are too large or too many, an SVG inside an SVG, GIF), and that a very complex drawing can still be slow or need much memory.

## Gates
fmt, clippy `-D warnings`, tests `--no-fail-fast`, MSRV 1.90, `cargo audit` (0 vulnerabilities, 10 allowed warnings), doc; CI green per commit.

## Prohibited
A new limit or scan of any kind; weakening a test (the revert removes the pre-scan's tests with its code: that is the only removal); `#[allow]`; a new dependency; editing `rfcs/`, `ROADMAP.md`, release notes; version, tag, release, publishing; a real-window run.

## Delivery
`.git-exclude/review-request/rfc-045-s3/README.md` (report only its path): the commits and CI runs, the grep and test count after the revert, the sentence added, the red-first log of commit 2, the two report-only items, anything not verified.

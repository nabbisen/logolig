# Developer Handoff — RFC 045, job S4: the ingest parse runs on the blocking pool

Role and rules as always (commits on `main`, gates chained with `&&` and their exit status tested before commit and push, the last line of each gate log read, `git log origin/main..` before every push, relative `cd`, no tags, no force-push, no history rewrite; wait for CI to be green on a commit before the next). Governing RFC: [RFC 045](../../accepted/045-svg-bounded-cost-of-embedded-content.md), "S3 result and S4"; review: `.git-exclude/reviewed/rfc-045-s3-review-2026-12-12.md`. No version, tag, release, real-window run.

## The defect (you found it, S3 report section 6)
`ingest_noted` (`crates/core/src/services/ingest.rs`) reads the file inside `spawn_blocking` but then calls `analyse` directly in the `async` function. `analyse` parses an SVG with `usvg` to learn its size, so the first parse of every SVG load occupies an executor worker. RFC 030 forbids this; S3 closed the same defect for the analysis.

## Job (one commit, red first)
Move `analyse` into the same `spawn_blocking` as `read_regular_file`: one blocking job that reads, then analyses, and returns the `Result<Ingested, AppError>`. Keep every error exactly as now: the read errors, the "the read did not finish" mapping for a join error (a panic), and the order of checks. The synchronous `ingest_bytes` / `ingest_bytes_noted` are unchanged.

**Test, red first** (`evidence/` as in S3): follow `the_svg_analysis_task_runs_on_the_blocking_pool` (a current-thread runtime that counts the threads it starts, only the blocking pool starts any). Drive the **real** `ingest_noted` on a small SVG file in a temporary directory; the observation is which pool runs the parse, not how long it takes. A single job means **one** started thread after the change; before it, the parse runs on the runtime thread, so the count of threads that did the parse is what you must be able to tell apart (design the observation so it is red on the unchanged code and say how; if one count cannot tell, use a marker the parse leaves, e.g. the thread name inside a test-only seam, but prefer no seam). No duration or memory assertion.

## Gates
fmt, clippy `-D warnings`, tests `--no-fail-fast` (base 578), MSRV 1.90, `cargo audit` (0 vulnerabilities, 10 allowed warnings), doc; CI green.

## Prohibited
A new limit, scan or dependency; weakening a test; `#[allow]`; changing a public signature of `logolig` (1.x: nothing public is removed or changed); editing `rfcs/`, `ROADMAP.md`, release notes; version, tag, release, publishing; a real-window run. `write_one_task` and `write_zip_task` stay as they are (small work; the report's note is enough).

## Delivery
`.git-exclude/review-request/rfc-045-s4/README.md` (report only its path): the commit and CI run, the red-first log and how the observation distinguishes the two cases, the test count, anything not verified.

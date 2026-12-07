# Developer Handoff — RFC 042, job D3: adopt the five major-version groups, the SVG bomb first

Role and rules as always (commits on `main`, gates chained with `&&` and their exit status tested before commit and push, `git log origin/main..` before every push, relative `cd`, no tags, no force-push). **Five commits, in the order below. Wait for CI to finish and be green on each before you edit the next one's files in the working tree.** Governing RFC: [RFC 042](../../accepted/042-dependency-refresh-and-advisories.md), "D2 result and D3"; the review of your D2 report is `.git-exclude/reviewed/rfc-042-d2-majors-review-2026-12-08.md`. You already have the manifests and the harness (`rfc-042-d2-majors/evidence/`): reuse them. **Not in this job:** `rfd`/`ashpd`/`zbus` (job E, later), `zip` (no pin), `vtracer`, `snora` 0.70, version, tag, release, a real-window run.

For **every** commit: only the lines the group needs in `Cargo.toml`, a comment above them giving the reason in one or two lines (your D2 table has the wording), `cargo update -p <the group's packages>` and **no other lock movement** (show the lock summary: added, removed, updated names; a package that is new to the tree gets its licence and `unsafe` count as in D1); gates (fmt, clippy `-D warnings`, tests `--no-fail-fast`, MSRV 1.90, `cargo audit`: 0 vulnerabilities and the warnings count, doc); the test count after the commit; CI green. Where a group changes output, the report shows it, as in D2.

## Commit 1: (d) `resvg`, `usvg` 0.50 and `tiny-skia` 0.12, `svgz` off (a security fix)
1. The manifest lines of your D2 report §2.1 (`default-features = false` and the explicit feature lists, with the comment: usvg 0.50 turns `svgz` on by default, an unbounded gunzip also of nested data URLs; keep it off). Check once more that no feature of the 0.50 default set other than `svgz` is lost for us (usvg `writer` comes in through `text`; say so in the report).
2. **Regression tests, red first against `2426d02`'s `Cargo.toml` (the 0.45 build) and against 0.50 with default features:** (a) an SVG with an `<image>` whose data URL holds a **gzipped small valid SVG** (for example a red rectangle) must **not** draw it (the observable: the rasterized pixel where the rectangle would be is not red; no huge payload in the test); show the test failing on both the base and the default-features build and passing on the adopted one. (b) the same inner SVG **not** gzipped, and a PNG data URL, **still draw** (the feature is not over-disabled): these two must pass on base and on the adopted manifest (same pixels). (c) a **lock guard**: a test that reads `Cargo.lock` and fails if the `usvg` package lists `flate2` among its dependencies (so a feature that something else turns on cannot bring `svgz` back unnoticed); the test names the reason in its message. Place the tests by RFC 039's layout.
3. Measure and report (one line each): the nested-gzip bomb of D2 (`svgz.txt` method) on the adopted build: the numbers; whether a **non-gzip** nested SVG data URL (an SVG that holds an SVG that holds an SVG, several levels, within the 8 MiB file limit) costs unbounded time or memory on the adopted build (measure at depth and size you can run; report what bounds it, or that nothing does).
4. Output: your D2 comparisons (555 artifacts, 144 pictures, probes) against base: identical, or say what differs.

## Commit 2: (a) `toml` 1
As in D2 (no source change expected). The dictionaries' dump comparison for both locales is part of the report.

## Commit 3: (c) `fast_image_resize` 6
As in D2 (no source change expected). The resize probe comparison.

## Commit 4: (b) `ico` 0.6
As in D2. Also: the stale comment in `crates/core/src/services/ico_writer.rs` (it says frames are BMP up to 48 px; the code writes PNG frames) is corrected in this commit. If any existing test compares ICO bytes, it is not edited to pass: say which and why it holds. Add one test that **decodes every frame of the default ICO and compares the pixels with the source's resize** (or the existing test of that, if there is one: name it), because the bytes now differ from the 1.31.0 files and the pixels are what must hold.

## Commit 5: (f) `snora` 0.69
1. `Cargo.toml` and lock: the four `snora*` packages. No code change expected; if one is needed, say what.
2. The **three documents that say the tick is a text glyph** (`README.md` is no longer one of them; check `docs/src/functional-spec.md` ~§14 and `docs/src/ui-a11y.md` the "Checked option" bullet) and the doc comment of `crates/app/src/ui/choice.rs:66`: bring them to what is true from 0.69 (the tick is drawn from a font of snora's own; where no system font has U+2713 nothing is missing). Keep the contrast numbers. Do not claim a real-window check.
3. Tests: the 144-picture comparison is not a test; the **ring clearance** matters: add (or extend the existing layout test) so that a focused control's ring is not clipped by the window edge at 360 px wide in every screen of the matrix (your D2 `ring-clipped-sides` method) and say whether it already held. If the existing tests already cover it, name them and add nothing.
4. In the report: the toast-stack behaviour (only toasts that fit whole are drawn) with its picture, as a **known behaviour**, and the `Holds` and `design::button` use sites for the later 0.70 job (a list with file and line).
5. The release-notes sentence for the owner and architect (not written into the notes by you): what a user sees from 0.69 (the ring 2 px farther out; the tick from snora's own font; the toast stack).

## Prohibited
Weakening or deleting any test or guard; `#[allow]`; any other `Cargo.toml` line than the groups'; `rfd`, `ashpd`, `zbus`, `zip`, `vtracer`, `snora` 0.70; editing `rfcs/`, `ROADMAP.md`, release notes; version bump, tag, release, publishing; a real-window run.

## Delivery
`.git-exclude/review-request/rfc-042-d3-adopt/README.md` (report only its path): a table of the five commits with their CI runs and test counts; per commit the lock summary, the output comparison and the measurements above; the red-first logs of commit 1; the doc edits of commit 5 (before and after); anything not verified.

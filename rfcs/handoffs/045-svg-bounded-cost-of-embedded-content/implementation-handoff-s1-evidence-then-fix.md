# Developer Handoff — RFC 045, job S1: bound the cost of pictures embedded in an SVG

Role and rules as always (commits on `main`, gates chained with `&&` and their exit status tested before commit and push, `git log origin/main..` before every push, relative `cd`, no tags, no force-push; **wait for CI to be green on a commit before you edit the next one's files**). Governing RFC: [RFC 045](../../accepted/045-svg-bounded-cost-of-embedded-content.md); read it whole, with D3's report (`rfc-042-d3-adopt`, section 2) and the review `.git-exclude/reviewed/rfc-042-d3-adopt-review-2026-12-08.md`. **This job runs before RFC 044's P1.** No version, tag, release, real-window run.

## Step A: evidence (scratch worktree of `main`; nothing committed; report it first)
1. Reproduce on current `main`, with payloads that a **test can afford** (the architect's own numbers are in the RFC: a PNG whose header declares 40000 × 40000 grey, 1.5 MB, 3.6 s and 7.6 GB; the `<use>` shape; the nested gzip). For the huge-picture case a test must not allocate what the attack allocates: state for each test how it observes the refusal without paying the cost (for example a header that declares a size over the limit and is refused **before** any pixel buffer exists; the time and peak memory of the refusing call are asserted small).
2. Find where `usvg` calls `resolve_data` for an `<image>` used through `<use>`: once per `<image>` or once per `<use>`? Measure with a counting resolver (as `analyze` already does with `resolve_string`).
3. Measure what the budget should be: the time and peak memory of a document that embeds one picture at the program's own raster limits (16 384 px, 50 megapixels) and of one that uses it 1, 10, 100 times by `<use>`; propose the per-document budget (RFC: start from 50 megapixels in total) with the numbers.
4. Which constants does `ingest` use for 16 384 px and 50 megapixels (file, line)? The embedded check uses **those**, not copies.
5. How are the picture's dimensions read without decoding (`imagesize` is in the tree through `usvg`; `image::ImageReader::into_dimensions` is another; a header parse for PNG, JPEG, GIF, WebP: which formats does `resvg` 0.50 with `raster-images` decode: say which and refuse the rest)? Pick the one that adds **no new package**; say what it adds if none can.

## Step B: the four rules, each its own commit, red first (the test fails on `main`, passes after)
1. **Nested SVG refused** (gzipped or not): in `svg.rs`, wrap the default data resolver (`ImageHrefResolver::default_data_resolver()`): for `image/svg+xml` return `None` and count it.
2. **Raster dimensions checked before decoding**, with ingest's constants; over the limit: `None`, counted.
3. **The per-document budget** from Step A.3, counted across all uses; over the budget: `None`, counted.
4. **The notice:** a refused picture appears in `SvgReport`/the existing advisory path (find how the existing "external resources" or "text not drawn" advisory reaches the user; reuse it). If an existing sentence fits, use it. If not, propose **one** sentence in English and Japanese in your report **and commit it** (keys in `en.toml` and `ja.toml`, the i18n tests green); the architect reviews the wording afterwards. The test: an SVG with a refused picture yields the advisory; one without does not.

After each commit: the existing tests T5, T10, T11 (a PNG data URL and a plain nested SVG: T11 now asserts the nested **uncompressed** SVG is refused too: edit that test's expectation **and say so**, because rule 1 changes it on purpose; T5, a normal small PNG, must keep drawing).

## Gates and measurements
fmt, clippy `-D warnings`, tests `--no-fail-fast` (554 + yours), MSRV 1.90, `cargo audit` (0 vulnerabilities, 10 allowed warnings), doc; CI green per commit. Repeat the four measurements of the RFC's table on the final state (the nested gzip; the 40000² PNG; the `<use>` shape with N = 10 and 200; nested data URLs) and put before and after side by side; **ingest and rasterize are both measured**, because the costs sit in different calls.

## Prohibited
Weakening a test except T11's expectation as said; `#[allow]`; a new dependency; touching the top-level raster limits; the 8 MiB file limit; editing `rfcs/`, `ROADMAP.md`, release notes; version, tag, release, publishing; a real-window run.

## Delivery
`.git-exclude/review-request/rfc-045-s1/README.md` (report only its path): Step A's findings with numbers, the commits and their CI runs, red-first logs, the before and after table, the proposed wording if any, anything not verified.

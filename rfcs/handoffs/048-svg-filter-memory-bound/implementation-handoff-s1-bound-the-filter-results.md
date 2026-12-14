# Developer Handoff — RFC 048, job S1: bound the filter results

Role and rules as always (commits on `main`, gates chained with `&&` and their exit status tested before commit and push, the last line of each gate log read, `git log origin/main..` before every push, relative `cd`, wait for CI on each commit, **a check skipped locally is not a pass**, no tag, no release, no real-window run). Governing RFC: [RFC 048](../../accepted/048-svg-filter-memory-bound.md), read it first. **Memory safety of your own probes:** never run a shape whose expected peak is above 8 GB; measure small counts and extrapolate.

## Part A: evidence, before any code (nothing committed)
1. From `resvg` 0.50's source (`filter/mod.rs`, `render.rs`, `lib.rs::max_filter_bbox`) and `usvg`'s (`Tree::filters()`, how filters, `feImage` and patterns are represented): **define "filter results alive at once"**: what is allocated, how large, when it is freed.
2. For each route, say **adds** or **does not add**, with a source line and a small measurement: (a) several filters on one element (`filter="url(#a) url(#b)"`); (b) nested groups that each have a filter; (c) `feImage` referring to an element that has a filter, to two or more levels; (d) a filtered element inside a `pattern`, a `mask`, a `clipPath`, a `marker`, and inside an embedded nested `svg` element; (e) CSS filter functions (`blur()`, `drop-shadow()`); (f) the same filter used by many elements (this must **not** count as more).
3. Does `Tree::filters()` list every filter the renderer can apply, including those of (d)? If a route escapes it, say how your walk reaches it.
4. Choose N between 32 and 64. State the worst peak at N at the render sizes 120, 512 and 1024 px (measured up to 8 GB, computed beyond). Check the files you can find for the largest real count (the system's SVGs; if Inkscape or its filter presets are on the machine, include them; do not download anything).

## Part B: the change (red first)
- **One place** where a parsed tree is accepted, so that `ingest` (the file is refused when it is opened), `rasterize`, `analyze` and library callers cannot differ. Today `ingest`'s `parse_svg_size` ignores a parse failure and lets the load succeed: a refusal must be a hard error there.
- **The error:** English and Japanese: "This SVG is too complex to convert. Simplify the drawing, or export it as a PNG and load that." / 「この SVG は複雑すぎるため、変換できませんでした。図形を単純にするか、PNG に書き出してから読み込んでください。」 (adjust only if a test of the wording rules fails; report it). A new `MessageKey` variant; for `AppError`, the smallest public addition that carries it, or none if an existing variant can without a false sentence; say which and why. **Nothing public is removed or changed** (1.x).
- **Tests, red first, no large memory:** they check refusal and acceptance by count, not bytes of memory: exactly N accepted, N+1 refused, each route of Part A that **adds** (refused when the stacked total is over N), a route that does not add (accepted), many elements sharing one filter (accepted), and the sentence in both languages. A mutation that removes the check must turn a test red.
- **Spec:** one or two sentences in `docs/src/functional-spec.md` beside the other SVG limits, true and no stronger than Part A shows: other costly shapes remain.
- A release-notes sentence in the report (not written into any file).

## Gates
fmt, clippy `-D warnings`, tests `--no-fail-fast` (base 582), MSRV 1.90, `cargo audit` (0 vulnerabilities), doc; CI green per commit.

## Prohibited
A scan of the file's text; dropping a filter silently; a new dependency; weakening a test; `#[allow]`; editing `rfcs/`, `ROADMAP.md`, release notes; version, tag, release, publishing; a real-window run.

## Delivery
`.git-exclude/review-request/rfc-048-s1/README.md` (report only its path): Part A's table with sources and measurements, N and why, the commits and CI runs, red-first logs, the public additions, the sentence for the notes, anything not verified. **If Part A shows that no bound over the tree can be sound, stop after Part A and report that; do not write code.**

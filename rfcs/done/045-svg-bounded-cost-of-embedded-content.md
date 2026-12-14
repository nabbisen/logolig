# RFC 045 — SVG input: the cost of embedded pictures must be bounded

**Status.** Implemented (1.32.0); accepted by the architect 2026-12-08 (a security finding of RFC 042's D2 and D3; the owner's rule "Security is really important"). S1 to S4 done and reviewed 2026-12-08 to 2026-12-12; what stays unbounded (the time and memory of a very complex SVG) is said in the release notes and continues in RFC 046.
**Priority.** P1
**Target version.** 1.32.0 (shipped)
**Touches.** `crates/core/src/services/svg.rs` (the options' `image_href_resolver`), the SVG tests, possibly one advisory sentence in `crates/i18n/locales/{en,ja}.toml`, `docs/src/functional-spec.md` (SVG input limits), release notes.

## Evidence
Our SVG options use `usvg`'s **default data resolver** for `data:` URLs (`svg.rs:44`: `resolve_data: ImageHrefResolver::default_data_resolver()`), so everything a data URL holds is decoded, whatever its size. The 8 MiB file limit bounds the file, not what a data URL expands to. Measured (D3's report and the architect's own run on `main` at `c584b99`, 2026-12-08):

| shape | file | cost | where |
| --- | --- | --- | --- |
| a gzipped SVG inside an SVG data URL | 348 KB | 4.6 s, peak 271 MB (closed by `usvg` 0.50 with `svgz` off, RFC 042 D3 commit 1) | ingest |
| **a PNG data URL whose header declares a huge size** | **1.5 MB** (40000 × 40000, one grey channel) | **3.6 s, peak 7.6 GB**; 20000 × 20000: 0.9 s, 1.9 GB; 80000² would need about 30 GB | rasterize |
| **`<use>` of an `<image>` that holds an SVG** (the inner is decoded and parsed once per `<use>`) | 1.89 MB with 200 `<use>` | 37 s ingest + 105 s rasterize, peak 3.45 GB (D3, linear in the number of `<use>`; about 160 000 of them fit in 8 MiB) | ingest and rasterize |
| nested data URLs only | up to 8 MiB | bounded by the file size (linear; 32 levels of base64 nesting, 378 of escaped text) | ingest |
| an exponential `<use>` chain of groups | 1.3 KB | refused by usvg itself ("nodes limit reached" at depth 18, 64 ms) | ingest |

So `usvg` bounds its own element count, but **a picture inside the SVG is decoded outside that bound**. Every row needs only that the user opens the file; there is no network. The top-level raster path is already bounded (64 MiB, 50 megapixels, 16 384 px on a side); the SVG path is not.

## Decision (architect)
**Embedded pictures follow the same rules as pictures the user opens, and an SVG does not contain an SVG.**
1. **A nested SVG (`image/svg+xml`, gzipped or not) in a data URL is not decoded.** A logo has no use for it, it is the amplifier of two rows above, and it matches the data-only policy of RFC 015 (external references are already not followed).
2. **A raster picture in a data URL is checked before decoding**: its dimensions are read from the header and refused beyond the **same limits as a file the user opens** (16 384 px on a side, 50 megapixels; use the constants that `ingest` uses, not new numbers).
3. **A total budget per document**: the sum of the pixels of all embedded pictures a document asks to decode is bounded (the limit is the dev's proposal from measurement, with the architect's approval: the same 50 megapixels as one picture is the starting point), so `<use>` repetition of a large picture does not multiply the cost. How repetition is counted is part of the spike (usvg may resolve the data URL once per `<image>` or once per `<use>`: measure which).
4. **A refused picture is not drawn and the user is told once**, with the existing SVG advisory mechanism (RFC 015 phase 2a: `svg::analyze` and the one notice), not silently: a logo that loses a picture without a word is misleading. If the existing sentence says only "other files", the dev proposes one wording change in English and Japanese in the report; the architect reviews it as a text change.

## Job
**S1 (one handoff).** First **evidence** (a scratch worktree, nothing committed): reproduce the four rows on current `main` with small committed-in-test payloads that need no large memory (the PNG header can *declare* a size the test never decodes; say how each test avoids the cost it checks), then decide the limits from measurement. Then the implementation on `main` in small commits, **red first** for each of the four rules, each green in CI before the next. Gates, 554 tests as the base.

## S1 result and S2 (architect, 2026-12-08, after the report `rfc-045-s1`)
S1 closed the memory cases (a PNG header declaring 40 000 × 40 000: 4.4 s and 7.8 GB before, 3 ms and 9 MB after; nested SVG, `<use>` of a nested SVG, repeated pictures: all bounded), with one budget (50 megapixels per document, every `<use>` charged the largest of its pixels, its bytes and 64 × 64), GIF refused, and the notice. **Decisions:** GIF stays refused (Logolig does not read GIF); the budget, the floor and the byte charge stay as built; the wording is accepted (two sentences, EN and JA); **a picture whose header cannot be read is not counted and not announced** (as before: the sentence says "very large or very many", and a damaged picture is neither).
**What S1 could not reach:** `usvg` base64-decodes a data URL once per `<use>` *before* it calls the resolver, so the **time** of a document with one big picture and many uses is the picture's bytes × the uses, even when every use is refused (1.3 MB × 1 000 uses: 1.55 s per parse; 2.8 MB × 5 000: 16.5 s; an 8 MiB file could hold about 70 000 uses of a 4 MB picture: minutes per parse, three parses per load). Memory is bounded; time is not, which is not "bounded cost".
**S2 (one handoff):** a pre-scan in `ingest`, before `usvg`, linear in the file: the product of the **longest `data:` URL** and the **number of `<use` elements** over a stated limit refuses the file with an error sentence (EN and JA, proposed by the dev, reviewed by the architect), chosen from measurement (about 1.2 s per 10⁹ bytes × uses in release today). Also **measure and report** the worst top-level `<use>` expansion under `usvg`'s own node limit (a 2 KB SVG): time and memory just under the limit; if it passes 2 GB or 10 s, the architect decides a second limit.

## S2 result and S3 (architect, 2026-12-08, after the report `rfc-045-s2`): the pre-scan is withdrawn
**What S2 showed.** The pre-scan I specified counts `<use` elements; the cost follows `<use>` *instances*. Nested groups multiply instances without adding elements (a 135 KB file passes at a 220th of the limit and costs about 49 s per load), and a prefixed `<svg:use>` is not counted at all.
**What I measured then (`main` at `29ba752`, release, ingest + rasterize, no picture in the file):** a 98 KB file with one long path repeated through nested `<use>`: 10 000 instances, **23.6 s and 1.9 GB** (about 10 times that at 100 000: not run); a 100 KB file with a marker on 20 000 vertices: **936 MB** (marker content is not counted by `usvg`'s node limit). Also `usvg` decodes with `decode_to_vec().ok()?`, so a data URL that fails at its last byte costs the whole decode and never reaches our resolver.
**Conclusion.** The cost of an SVG cannot be bounded by looking for particular shapes in the file. A walk that models `usvg`'s expansion (the report's S3 proposal) would close one shape among several and would have to agree with `usvg` on every referencing mechanism.
**Decision.** (1) **Revert the pre-scan** (`29ba752`) before any release: it bounds only the naive case, and it adds a public `AppError` variant and `MessageKey` that a 1.x release could never remove, a new sentence and a hand-written scanner. Specifying it was my error. S2's first commit (a damaged picture is not announced) stays. (2) **What this RFC promises, exactly:** pictures embedded in an SVG are held to the program's own picture limits (S1). It does **not** bound how long a very complex drawing takes or how much memory it needs; the functional specification and the release notes say so. (3) A complete bound needs the SVG work in a process that can be stopped: [RFC 046](../proposed/046-svg-work-in-a-stoppable-process.md), proposed, the owner's scope. (4) `analyze_svg_task` parses inside an `async` block, against RFC 030's rule; it moves to the blocking pool in S3.

## S3 result and S4 (architect, 2026-12-12, after the report `rfc-045-s3`)
S3 is done: the pre-scan is reverted (`499ca18`; no trace of its error variant or message key outside `rfcs/`, so nothing was promised in 1.x), the functional specification says that the limits are for pictures and that a very complex drawing can still take long or much memory, and the SVG analysis runs on the blocking pool (`a057a03`, red first, observed by pool and not by time). 578 tests.
**New fact:** closing the window does **not** end a running job. iced's runtime is dropped on exit and tokio waits without a time limit for started blocking jobs (shown from the source and by a 20-line program: 3.0 s for a 3 s job). **Decision:** no custom executor that abandons jobs on exit: it could cut a save in half. The statement goes in the release notes after the real-window check; the complete answer is [RFC 046](../proposed/046-svg-work-in-a-stoppable-process.md).
**S4:** the first parse of every load (`analyse` in `ingest_noted`) still runs on an executor worker; it moves into the same blocking job as the read. `export-spec.md` again says that a damaged picture is not announced.

## Not in scope
Time-limited or killable parsing in a child process (a larger design, and nothing here shows it is needed once the amplifiers are closed); changing the 8 MiB file limit; SVG text and external resources (RFC 015); the top-level raster limits.

## Risk
A legitimate SVG with a nested SVG or a very large embedded picture stops drawing that part. The advisory says so. Such files are rare for a favicon source; the limits are those of the program's own raster input, so nothing a user could open as a PNG is refused as an embedded picture.

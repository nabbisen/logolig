# RFC 045 — SVG input: the cost of embedded pictures must be bounded

**Status.** Accepted (architect, 2026-12-08; a security finding of RFC 042's D2 and D3; the owner's rule "Security is really important"). Not implemented.
**Priority.** P1
**Target version.** 1.32.0 (the owner's confirmation of the scope change is asked in the review file; the architect recommends it)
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

## Not in scope
Time-limited or killable parsing in a child process (a larger design, and nothing here shows it is needed once the amplifiers are closed); changing the 8 MiB file limit; SVG text and external resources (RFC 015); the top-level raster limits.

## Risk
A legitimate SVG with a nested SVG or a very large embedded picture stops drawing that part. The advisory says so. Such files are rare for a favicon source; the limits are those of the program's own raster input, so nothing a user could open as a PNG is refused as an embedded picture.

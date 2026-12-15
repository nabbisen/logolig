# RFC 048: A filter in an SVG may not make the renderer hold an unbounded number of pictures

**Status.** Withdrawn (architect and owner, 2026-12-15). Accepted, then taken back the same day: job S1 showed that the decision below is not sound (see "S1 result"); the owner agreed that RFC 046 is the one bound and accepted the gap on Windows and for library users. Never implemented; kept as a record.
**Priority.** P1
**Target version.** the next release (the owner decides whether that is 1.33.0 or a 1.32.1)
**Touches.** `crates/core/src/services/svg.rs` (and the place the parsed tree is accepted), `ingest.rs`, the error and message key, the two locale files, tests, `docs/src/functional-spec.md`.

## Evidence
The renderer (`resvg` 0.50, `filter/mod.rs`) keeps **the result of every primitive of a filter** until the filter is finished, each a picture of the filter's region; the region is clamped to 5 × the canvas on each side (25 × its area). Measured by the architect on `main` (release; ingest then rasterize; `resvg` as locked), with one filter of N flood primitives over a very large region:

| file | primitives | render size | peak memory |
|---|---|---|---|
| 0.3 KB | 10 | 512 px | 260 MB |
| 0.7 KB | 50 | 512 px | 1.26 GB |
| 1.2 KB | 100 | 512 px | 2.5 GB |
| 0.7 KB | 50 | 1024 px | 5.0 GB |

The cost is linear in the count. The dev's spike measured 10 GB for 100 primitives at 1024 px. A kilobyte of input can ask for tens of gigabytes. **Nested filtered groups did not accumulate** in the same probe (70 MB at 50 levels), and a chain through `feImage` did not either (about 600 MB at 8 levels); both are probe results, not proofs.

This is present in 1.32.0 and earlier. The 1.32.0 notes say that a very complex drawing can need much memory; this shape is far smaller and faster than what they show. The user has to open the file; there is no network.

**Real files:** 262 filters in 2 368 SVG files on the architect's machine hold at most **20** primitives (one file); nearly all hold 8 or fewer.

## Decision (architect)
1. **Bound the number of filter results alive at once**, computed from the **parsed tree** (`usvg::Tree`, what `resvg` renders), not from the text of the file. RFC 045's withdrawn pre-scan failed because it looked at the text and the cost follows what the renderer expands; this looks at what the renderer is given.
2. **The limit N is between 32 and 64**, chosen by the job from evidence. The number of results alive is defined from `resvg`'s source, with every way filters can stack (a filter on nested groups, several filters on one element, `feImage` referring to an element, patterns, masks, clip paths, markers) shown to add or not to add.
3. **A file over the limit is refused when it is opened**, with one sentence in English and Japanese, not silently drawn without the filter. The sentence is the one RFC 046 needs for a drawing that is too complex, so the public addition is made once. The public addition is the smallest that carries it.
4. **This closes one shape.** Long paths and markers repeated many times remain unbounded in time and memory; the complete bound is RFC 046. This rule also protects what RFC 046 cannot: users of the `logolig` library, and Windows, where no memory limit is possible with the standard library.

## Not in scope
The time of costly primitives (large morphology radius, turbulence octaves, convolution order); paths, markers and `<use>` expansion; changing `resvg`.

## Risk
A legitimate drawing with more than N primitives in one filter would be refused. None was found in 262 real filters; the sentence tells the user what to do (simplify, or export as PNG).

## S1 result (architect, 2026-12-15, after the report `rfc-048-s1`): the premise is false
The evidence section's "the region is clamped to 5 × the canvas on each side" is **wrong for a rotated or skewed filtered group**: `resvg` maps the clamp back through the inverse of that transform, so a single picture can be far larger. A limit on the **number** of results therefore does not bound memory. Other intermediate pictures (pattern tiles, which are not clamped to the canvas; chains of masks and clip paths; nested opacity groups) show the same growth without any filter.
A bound over the parsed tree that weighs **size** as well as number is possible (the report's rule A) but copies the renderer's own arithmetic, must be re-read at every `resvg` update, and still leaves paths and markers. **Recommended: do not build it; RFC 046, which measures what is really used, is the bound.** The owner decides, because the Windows program and library users would stay unprotected.

# RFC 041 — Migrate to vtracer 1.0 (a new tracing engine, not a version bump)

**Status.** Accepted (architect, 2026-11-30; the owner asked for `vtracer` 1.0 on 2026-11-30 and accepted the recommendation to do it; the order was changed after the trial, see below). **Spike first, adoption gated.** Not implemented.
**Priority.** P2 (security hygiene and a maintained tracer; the output of every vector preset may change)
**Target version.** 1.33.0 (moved from 1.32.0 on 2026-12-08: the owner authorized bringing 1.32.0 forward without it, to ship two security fixes; see ROADMAP)
**Touches.** `Cargo.toml` (one value), `Cargo.lock`, `crates/core/src/services/vectorize.rs` (three call sites), the vector presets (RFC 022), the golden and quality tests, performance bounds (RFC 030), release notes.

## Evidence (architect's trial, 2026-11-30, a scratch worktree of `main` at `7895574`, not the repository)

- `vtracer = "1.0"` (from `"0.6"`, current 0.6.5; 1.0.0 is on crates.io) and `cargo update -p vtracer`. **It does not compile**: `vtracer::ColorMode` and `vtracer::convert` no longer exist and `Config` has no `color_mode` field (three errors, all in `crates/core/src/services/vectorize.rs`: the import, `convert(color_image, config)`, and the preset table). The crate's README describes a new pipeline ("the 1.0 tracing engine": pluggable frontends, curve fitters, colour fitting, output optimization, simplification, a seam-free mode, watershed clustering, adaptive thresholds, fixed palettes). So **every preset's output may change**, and the presets of RFC 022 were tuned against the old engine (`corner_threshold`, `filter_speckle`, `color_precision`, `hierarchical`).
- **The lock changes a lot, in our favour:** about 33 packages leave (the whole old chain: `image 0.23`, `clap 2`, `atty`, `ansi_term`, `adler`, `adler32`, `deflate`, `gif 0.11`, `png 0.16`, `tiff`, `winapi*`, `hermit-abi 0.1`, and others), `visioncortex` 0.8.10 → 0.9.3, and **eight packages are added**: `aliasable`, `flo_curves`, `heck`, `ouroboros`, `ouroboros_macro`, `proc-macro2-diagnostics`, `roots`, `yansi`.
- **`cargo audit` on the trial lock:** **0 vulnerabilities, 7 allowed warnings** (down from 11: the four of the old chain are gone; none of the eight new packages has an advisory). The seven left are the iced/zbus group, `paste`, `rustybuzz`, `ttf-parser`, `lru`.
- Not measured: the new engine's output, speed and memory on our inputs; the unsafe code inside `ouroboros`/`aliasable` (a self-referential-struct macro with an unsoundness history in old versions; the version in the lock is 0.18.5).

## Why not before 1.31.0
The release candidate for 1.31.0 (RFC 039 and RFC 040) is ready and the owner authorized the cut on 2026-11-30. This RFC replaces a one-line dependency change by a migration with a design question (preset quality), so it must not delay that release or ride into it unmeasured.

## Jobs

**V0, the spike (evidence, nothing merged).** In a scratch worktree: port the three call sites to the 1.0 API (the smallest change that compiles and produces an SVG for each of our three presets; record which 1.0 settings correspond to `corner_threshold 45`, `filter_speckle 8`, `color_precision 8`, `Hierarchical::Stacked`, and what the defaults are). Then compare, on the RFC 022 fixture set (the 25 hard-edged and anti-aliased shapes of `rfc-022-sharp-spike`, the logo, and a noisy colour field) and for the three presets: (1) **quality:** the interior angle of the traced outline at each true corner (RFC 022's method) and the error against the source; (2) **size:** path segments and SVG bytes; (3) **speed and memory:** time and peak memory at the size cap of RFC 030, against 0.6.5; (4) **dependencies:** the unsafe code in the eight added packages (a `cargo geiger`-like count if the tool is installed, otherwise a grep for `unsafe`), their licences (`cargo deny` if the project runs it, otherwise the licence fields), their maintainers' activity. Pictures of the same logo traced by both engines for the owner's eyes. A plain recommendation: adopt, adopt with changed preset values, or wait.

**V1, the migration (only if V0 says adopt).** The port, the preset table with the values V0 found, golden and quality tests re-baselined **with each change explained** (none re-baselined to make a test pass), RFC 030's cost bound re-checked, `cargo audit` 0 / 7 expected, release notes.

## Decision rule (architect, after V0)
Adopt when the corner quality of `Sharp` is not worse than RFC 022's 45-degree result, no preset's speed or memory exceeds RFC 030's bound, and the added packages have no known soundness issue in the locked versions. If the new engine is better in some respects and worse in others, a presets decision goes to the owner. If it is worse, stay on 0.6.5 and keep the four allowed warnings listed (they are triaged).

## Not in scope
New vectorization options for users (the engine's new modes are not exposed; RFC 022 and §5 "reduce decision fatigue" stand); changing the `Default` preset's meaning beyond what the new engine forces.

## Risk
Medium: user-visible output of an existing feature. That is why it is a spike first and a separate release.

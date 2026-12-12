# Developer Handoff — RFC 042, job D4: the yanked crates, then the compatible refresh

Role and rules as always (commits on `main`, gates chained with `&&` and their exit status tested before commit and push, the last line of each gate log read, `git log origin/main..` before every push, relative `cd`, no tags, no force-push, no history rewrite). **Two commits. Wait for CI to be green on the first before you start the second.** Governing RFC: [RFC 042](../../accepted/042-dependency-refresh-and-advisories.md), "D4"; review: `.git-exclude/reviewed/rfc-045-s4-review-2026-12-12.md`. No real-window run, no version, tag or release.

## Commit 1: the four yanked crates
`cargo audit` reports `serde`, `serde_core`, `serde_derive` 1.0.229 and `owned_ttf_parser` 0.25.1 as **yanked**. Fixed versions exist: `serde*` 1.0.230, `owned_ttf_parser` 0.25.3.
1. Save `cargo audit` as it is (14 allowed warnings, 0 vulnerabilities).
2. `cargo update -p serde -p serde_core -p serde_derive -p owned_ttf_parser`. **`Cargo.lock` changes only those four** (show the diff; if anything else moves, say what and why). No `Cargo.toml` change.
3. Gates: fmt, clippy `-D warnings`, tests `--no-fail-fast` (**582**), MSRV 1.90, `cargo audit` (**0 vulnerabilities, and the four yanked warnings gone: 10 allowed warnings**; say if the count differs and why), doc. CI green.

## Commit 2: the rest of the compatible refresh
1. `cargo update` (everything within the requirements; no `Cargo.toml` change; **no major version**). The dry run at `99c825b` lists 21 packages; the others to expect: `tokio` 1.54.1 → 1.54.2, `ab_glyph`, `ahash`, `cc`, `indexmap`, `roxmltree`, `siphasher`, `simd_cesu8`, `combine`, `calloop-wayland-source`, `find-msvc-tools`, **`lucide-icons` 1.88 → 1.90**, **`moxcms` 0.8.1 → 0.8.2 and `pxfm` 0.1.30 → 0.2.1**. Record package count, `cargo tree -d` count and the size of `target/release/logolig` before and after (as in D1).
2. **Two comparisons with outputs, before and after (the same inputs, both builds, release, `--locked`):**
   - **Colour-managed pictures** (`moxcms`/`pxfm`, in `image`): a PNG and a JPEG with an embedded ICC profile (non-sRGB, e.g. Display P3, and one grayscale with a gamma) through the real `ingest` + export path of `crates/core`: **the bytes of every exported file** (sha256) identical, or, if not, the first differing file, the pixel difference and what changed. Build the inputs with a small committed-nowhere script in scratch; say how.
   - **The icon font** (`lucide-icons`): which glyphs the application uses (grep for the icon names); that each still exists in 1.90 with the same codepoint (compare the two crates' tables), and, if the headless matrix renders any, that its captures are unchanged. A removed or renamed icon is a stop-and-report.
3. `pxfm` 0.2 is a 0.x **minor** step pulled by `moxcms`' own requirement: say which requirement allows it, and that `cargo audit` and the licence field (`cargo deny` if the repo uses it; else the `Cargo.toml` of the crate) are unchanged. List every package **added** or **removed** (with licence and a grep count of `unsafe`, for added ones).
4. What a user may see changes only through `iced`/`winit`-side patch updates (`calloop-wayland-source`, `ab_glyph`): run the whole suite and the headless layout matrix and focus tests; say "nothing seen" or what changed. If a test needs touching, stop and report; do not edit a test to make it pass.
5. Gates as in commit 1 (tests **582**); `cargo audit` 0 vulnerabilities, warnings count stated; CI green.

## Prohibited
Any `Cargo.toml` change; any major version; `vtracer`; weakening or deleting a test or guard; `#[allow]`; editing `rfcs/`, `ROADMAP.md`, release notes; version bump, tag, release, publishing; a real-window run.

## Delivery
`.git-exclude/review-request/rfc-042-d4/README.md` (report only its path): the two commits and their CI runs; the audit before and after; the `Cargo.lock` diff of commit 1 and the summary of commit 2 (updated, added, removed); the two comparisons with their hashes or differences; the before-and-after numbers; what was looked at for user-visible change; anything not verified.

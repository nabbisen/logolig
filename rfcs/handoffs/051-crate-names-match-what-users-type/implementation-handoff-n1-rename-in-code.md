# Developer Handoff — RFC 051, job N1: the rename in code, workflows and scripts

Role and rules as always (commits on `main`, gates chained with `&&` and their exit status tested before commit and push, `git log origin/main..` before every push, relative `cd`, wait for CI on each commit, **no version change, no tag, no release, no publication**). Governing RFC: [RFC 051](../../accepted/051-crate-names-match-what-users-type.md); read it fully first, including the SemVer-exception section and the owner's decisions. The owner's words to keep in mind: **minimal and optimized; do not make it more complicated than needed.** The owner reads the 1.34.0 notes; the documents are job N2, not this one.

## The change
| Package now | Package after | Directory |
|---|---|---|
| `logolig` (library) | **`logolig-core`** | `crates/core` |
| `logolig-app` (program) | **`logolig`** | `crates/app` (the binary stays `logolig`) |
| `logolig-i18n` | `logolig-i18n` (depends on `logolig-core`) | `crates/i18n` |
`version` stays `1.33.0` in this job (the release job moves all to 1.34.0); the workspace dependency becomes `logolig-core = { version = "1", path = "crates/core" }`.

## Items
1. **Manifests:** the three `Cargo.toml` (name, description text that says "logolig::MessageKey" → `logolig_core::MessageKey`, dependencies), the workspace `Cargo.toml`. If the `[[bin]] name = "logolig"` table becomes redundant (cargo's default is the package name; check that the binary file name stays `logolig` on Linux and `logolig.exe` on Windows, and that `cargo run -p logolig` works), keep it only if removing it changes something; say which.
2. **Source:** `logolig::` → `logolig_core::` in `crates/app`, `crates/i18n`, `crates/core` (tests, doc tests, doc comments that are code paths). Mechanical, then **read every hit by eye**: the product name "logolig" in strings, comments and test fixtures stays. **No alias** (`package = ...` under the name `logolig`): the program's own name and its library dependency must not be the same word. List the number of changed lines per crate.
3. **Runtime behaviour must not change.** Search for anything that derives a name from the package: `CARGO_PKG_NAME`, `env!`, `option_env!`, `module_path!`, a settings or state directory name, the application id, the user agent, a window title, the worker's program name. (The architect's grep found no `CARGO_PKG_NAME`; confirm for the others.) **Prove** by test or a run that the settings path, the window/app id and the worker's start (`--svg-worker`) are unchanged.
4. **`Cargo.lock`:** only the package names (and the dependency edges) change; show the diff stat.
5. **Workflows and scripts:** `.github/workflows/windows-package.yml` (`-p logolig-app` twice → `-p logolig`), `scripts/*` and every other command that says `-p logolig` for the core (→ `-p logolig-core`) or `-p logolig-app` (→ `-p logolig`); `ci.yml` (any `-p` or package filter). List each.
6. **`scripts/flathub-update.sh`:** the manifest in Flathub's repository builds with `-p logolig-app`, and only the owner changes that line in the pull request. Add a check **before anything is written**: if the manifest text contains `-p logolig-app` and the tag's workspace has no package of that name (read `Cargo.toml`/`crates/*/Cargo.toml` of the tag with `git show`), stop with a plain message naming the manifest line number and the replacement (`-p logolig`), and saying that the pull request must change it. A test in `flathub-update-test.sh` (red first): a fake manifest with the old line and a tag with the new package name → refuses, nothing written; with the new line it proceeds. Note in the message that the CI run of the tag will show this, by design, until the owner's pull request changes the line.
7. **A small fix from the review of RFC 050 W1:** in `.github/workflows/flathub-update.yml` the line `echo "tag $TAG (event ${{ github.event_name }}, ref ${{ github.ref }})"` puts the event's ref into the shell text. Use the environment variables (`$GITHUB_EVENT_NAME`, `$GITHUB_REF`) instead. `actionlint` clean.
8. **Publishing preparation, read-only:** `cargo package --list -p logolig-core` and the same for `logolig-i18n` and `logolig` (they must succeed offline for the first crate; the later ones need the earlier published, as before: say so), and confirm the three `description`/`readme`/`repository` fields are sensible. **Do not publish.**

## Not in this job
Documents (README, docs, packaging text: job N2, with the guard), the stub crate `logolig-app` (N2), the version, the release notes, the Flathub manifest (the owner's file), the 1.x rule's text.

## Gates and evidence
fmt, `clippy --workspace --all-targets --all-features -D warnings`, tests `--no-fail-fast` (**base 736**; any new test listed; the count otherwise unchanged), MSRV 1.90, audit (0 vulnerabilities, 10 allowed warnings), doc, `check-rfcs.sh`, `flathub-update-test.sh` with shellcheck, Windows `check --all-targets --target x86_64-pc-windows-gnu`, CI green; after the commit the architect starts the Windows workflow. Red first for item 6; a mutation for item 3 (a test that would catch a changed settings path or app id: show it turns red when the name changes).

## Delivery
`.git-exclude/review-request/rfc-051-n1/README.md` (report only its path): the commits and CI, the per-crate counts, the grep results of item 3 with the proof, the Cargo.lock diff stat, the list of workflow/script changes, the check of item 6 red-first, the package-list results, and what you could not test.

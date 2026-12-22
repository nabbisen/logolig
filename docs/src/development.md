# Development guide

How to build, test and change Logolig. Start with [`architecture.md`](./architecture.md) (the goals, the
module layout, the state model and the message flow); the behaviour is in
[`functional-spec.md`](./functional-spec.md), the files it writes in [`export-spec.md`](./export-spec.md), the
accessibility commitments in [`ui-a11y.md`](./ui-a11y.md). People who only want to use the program read the
[user guide](./user-guide.md).

## The crates

- `crates/core` (package `logolig-core`): pure domain types and image processing. **No iced, snora or other GUI
  dependency**: the dependency graph enforces it, because the crate does not list one, so importing iced
  there does not compile.
- `crates/i18n` (package `logolig-i18n`): the bundled dictionaries and locale resolution.
- `crates/app` (package `logolig`): the iced and snora GUI, the program `logolig`.

All three are published on crates.io and carry the same version. A fourth, `crates/app-retired` (package `logolig-app`), is a stub that only says the program was renamed. For the two libraries a public item is not
removed or renamed within 1.x; a change that would break that waits for 2.0 (the release notes say so under
"Upgrade notes").

## Building from source

Rust 1.90 or newer (`rust-version` in the workspace `Cargo.toml`; CI checks it).

```sh
git clone https://github.com/nabbisen/logolig
cd logolig
cargo run -p logolig --release              # build and start
cargo install --path crates/app             # or install the `logolig` program into ~/.cargo/bin
```

## The gates

What CI runs on every pull request and every push to `main` (`.github/workflows/ci.yml`, five jobs); run the
same before you push:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo +1.90 check --workspace --all-targets --all-features --locked     # the minimum Rust version
cargo audit
```

The `fmt` job also runs `scripts/check-rfcs.sh` (the RFC index, handoff folders and every link in the
documentation and the README), `scripts/appx-version.sh check`, `scripts/metainfo-version.sh check`, `scripts/crate-names.sh check` (the crate names: a live file does not use the names
of before 1.34.0; its cases are in `scripts/crate-names-test.sh`) and the test of the Flathub update scripts
(`scripts/flathub-update-test.sh`; see "Releasing" below). `cargo audit` reads `.cargo/audit.toml` for the two reviewed exceptions.

## Tests

The tests run at three levels, each used for what it can prove cheaply.

1. **Logic and state:** plain `update()` and library tests, with no interface.
2. **The headless interface:** the whole `view` is laid out on the CPU, without a window, a GPU or a display
   (`iced_test`), and checked in every combination of window size, screen, language and theme: nothing lies
   beyond the edge, no text is squeezed to nothing, every interactive area is at least 24 × 24 px, the
   controls are fully visible, and the keyboard model holds (Tab visits every control in the order of the
   screen, the focused control is always in view, no control can be reached by the pointer but not by Tab).
   They live in `crates/app/src/tests/ui_layout/` and run with the rest of `cargo test`. They use the fonts
   kept in `crates/app/test-assets/fonts/` (see its [README](/crates/app/test-assets/fonts/README.md)) and not
   the machine's, so that the answer is the same everywhere; a headless size agrees with a real window to
   within about a pixel, so this level finds layout defects and does not judge how text reads.
3. **The real window:** for what needs eyes or a real desktop portal, a few captures at a time, with the
   scripts in `scripts/` (`gui-session.sh`, `gui-verify.sh`).

A headless property that fails today is not committed red: its known failures are a named list in the test
(`KNOWN`), a job that fixes one deletes its entry, and a test also fails if an entry no longer matches
anything, so the lists end empty (they are empty now).

Tests live apart from the code they test, in a `tests.rs` file and a `tests/` folder next to the module
(RFC 039); a test fails if the tree drifts from that rule. Two source tests keep user-visible text in the
dictionaries: see the Internationalisation section of the functional specification.

## Adding a language

1. Add a variant to `Locale` (`crates/i18n/src/locale.rs`) and put it in `Locale::all()`, `as_bcp47` and
   `from_bcp47`.
2. Create `crates/i18n/locales/<tag>.toml` with **every** key of `en.toml`: a missing key does not fail the
   build, it makes the dictionary fail to parse when the program starts (`Dictionary::load` panics), and
   the i18n tests catch it.
3. Add the `include_str!` and its `match` arm in `crates/i18n/src/dictionary.rs`.
4. Give the language its own name: a `LocaleName…` key (`crates/core/src/message_key.rs`) in every
   dictionary, and a choice in the language group of the Settings page (`crates/app/src/ui/settings_page.rs`).
5. Run the gates: the compiler lists the places that `match` on `Locale`, and the i18n tests check the
   dictionary.

## RFCs and the plan

Design decisions are recorded as RFCs under [`rfcs/`](/rfcs/); how an RFC moves from `proposed/` through
`accepted/` to `done/` (or `archive/`) is the lifecycle policy in [`rfcs/README.md`](/rfcs/README.md). The
order of work is in [`ROADMAP.md`](/ROADMAP.md); release notes are in `docs/release-notes/`.

## Releasing

A release is mostly done by CI (RFC 053). Three things stay with people, because they are decisions: the release notes, the
signed tag (the decision to release), and the merge on Flathub. The checklist and the
authorizations are in [`ROADMAP.md`](/ROADMAP.md) §5 and §6 (every release is authorized separately); RFCs are named, not
linked, because they move between folders.

1. **The release commit is ready** (architect, with the developer): the version in `Cargo.toml` (all four crates take it),
   `Cargo.lock`, the Microsoft Store manifest version, a MetaInfo `<release>` entry for the version with the release day's
   date and the screenshot URL at the tag, and `docs/release-notes/X.Y.Z.md`. CI and `Flatpak upstream files` are green on it.
   `scripts/release-check.sh tree X.Y.Z` lists every fact and says what is missing; it passes on the finished commit.
2. **A rehearsal** (required before the first release with a changed pipeline, because the run after the tag has no pause; otherwise optional): Actions, *Release*, *Run
   workflow*, with the version. It runs the gate, the Windows build, the Flathub build (the Flathub patch and Flatpak build for the
   commit that would be tagged, so the tag only adds your decision; its artifact `flathub-rehearsal-X.Y.Z` is never for taking) and
   the crates.io state, prints what would be published, and cannot publish anything.
3. **The owner authorizes the release, then the tag:** a signed, annotated tag `X.Y.Z` (no `v`) on that commit, on `main`,
   pushed to `origin`. The push starts the *Release* run: the gate (`scripts/release-check.sh` and
   `scripts/release-check-online.sh`: versions, notes, dates, GitHub's verification of the signature, CI on the commit,
   `cargo package`), the Windows package and tests, the Flathub patch (evidence), and a report.
4. **Publication, by itself:** the report says who pushed the tag, its commit and its signature, and which crates would be
   published. There is no approval click: when the gate, Windows and the report are green, the publish job starts by itself.
   **To stop a tag pushed by mistake, cancel the run on its page while the Windows job is still running** (15 to 25 minutes);
   after the publish job has begun nothing can be undone. The publish job checks that you started the run and that the tag
   still names the checked commit and is still verified by GitHub, creates the GitHub Release as a draft (titled with the bare
   version, text from the release notes), gets a short-lived crates.io token (Trusted Publishing; no token is stored anywhere),
   publishes `logolig-core`, `logolig-i18n`, `logolig` and last the retired `logolig-app` stub, in that order
   (`scripts/release-crates.txt`), and makes the Release public only after the four crates are on crates.io. A crate already
   published with identical content is skipped, so a failed run can be started again; different content stops the run.
5. **The Flathub update** (the owner: the manifest is the owner's, RFC 023): the *Flathub update* job of the run leaves the
   finished patch and its report as the artifact `flathub-update-X.Y.Z` (`packaging/README.md` has the owner's commands).
   Read it, apply it in your clone of `https://github.com/flathub/io.github.nabbisen.Logolig`, commit and open the pull request
   by hand, in your own words (Flathub's policy on AI-written content, RFC 023). Flathub then builds it.
6. **See the version appear:** `scripts/flathub-check.sh X.Y.Z --wait` asks Flathub every 5 minutes, for at most 3 hours.

**One-time setup** (the owner): the GitHub environment `release` (deployments only for tags; no reviewer) and, on crates.io, a
trusted publisher per crate (repository `nabbisen/logolig`, workflow `release.yml`, environment `release`). A crate that does not
exist yet cannot have one: publish its first version by hand before pushing the tag (the publisher adopts it when it is identical
to the tag's package), then add its trusted publisher.

**By hand, if the pipeline cannot be used:** push the tag; create the GitHub Release from the notes; run
`cargo publish --locked -p NAME` for `logolig-core`, `logolig-i18n`, `logolig` and last the retired `logolig-app` stub, in
that order (each later crate depends on the earlier ones); then `scripts/flathub-update.sh X.Y.Z path/to/the/flathub/checkout --build`.
`scripts/release-publish-crates.sh X.Y.Z --dry-run` shows what is and is not on crates.io.

The generator that `scripts/flathub-update.sh` runs is pinned: to change it, edit `GEN_COMMIT` and `GEN_SHA256` at the top of the
script in a reviewed commit. The scripts' tests (`scripts/release-check-test.sh`, `release-check-online-test.sh`,
`release-publish-crates-test.sh`, `release-guard-test.sh`, `release-workflow-test.sh`, `flathub-update-test.sh`) run in CI, in the `fmt` job.

## Versioning and what the split is for

This repository is **v1**: the iced-based native desktop program, versioned with SemVer (tags have no `v`
prefix). `logolig` carries no GUI-framework dependency on purpose, and the `SettingsStore` trait is the seam
that keeps storage out of the interface code: a front end for another environment, a browser build for
example, could reuse the core with a store of its own. **No such front end is planned**; nothing in the
roadmap or in an RFC schedules one.

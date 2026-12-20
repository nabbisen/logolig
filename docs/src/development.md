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

The sequence from the tag to the new version on Flathub. Steps 1 to 4 are the project's release checklist
([`ROADMAP.md`](/ROADMAP.md) §5, applied to every release; the authorizations are in §6 there); steps 5 to 7 are the
Flathub update (RFC 044, in [`rfcs/`](/rfcs/); an RFC moves between folders, so it is named here and not linked).

1. **The release commit is ready** (architect, with the developer): the gates are green in CI on it, the documentation
   and the RFC statuses are current, the Flathub MetaInfo has a `<release>` entry for the version and the Microsoft Store
   manifest version matches (`scripts/metainfo-version.sh check` and `scripts/appx-version.sh check` run in CI), and the
   release notes are in `docs/release-notes/X.Y.Z.md`.
2. **The owner authorizes the release** (ROADMAP §6: every release is authorized separately).
3. **The tag:** a signed, annotated tag `X.Y.Z` (no `v`) on that commit, pushed to `origin`. A tag push also starts the
   non-blocking Windows package workflow (`.github/workflows/windows-package.yml`), which also runs the SVG worker's pipe
   test (`worker_process`) on the release build, the GUI-subsystem program that is packed.
4. **The GitHub Release and crates.io:** the release is titled with the bare version, `X.Y.Z`, from the release notes
   (ROADMAP §5, item 5; the owner publishes, or authorizes the architect to). The crates are published in the order
   `logolig-core`, `logolig-i18n`, `logolig`, and last the retired `logolig-app` stub (`crates/app-retired`); each later crate depends on the earlier ones (ROADMAP, release 1.29.0).
5. **Prepare the Flathub update** (the owner: the manifest is the owner's, RFC 023; nothing is written outside the checkout): clone
   `https://github.com/flathub/io.github.nabbisen.Logolig` (branch `master`) and run, from this repository,

   ```sh
   scripts/flathub-update.sh X.Y.Z path/to/the/flathub/checkout        # add --build to build and lint it too
   ```

   It checks the tag (annotated, on `origin`, with the release in the MetaInfo), regenerates `cargo-sources.json` from
   **the tag's** `Cargo.lock` with a generator pinned by commit and sha256, changes only the `tag:` and `commit:` lines
   of the manifest (and, for a tag whose program package is called `logolig`, the old package name in the manifest's build line,
   named in its output), and prints the diff. It never runs `git add`, `commit` or `push`, and it needs no token.
6. **Read the diff, then commit and push or open the pull request in the Flathub repository yourself** (the owner: the
   manifest is the owner's, and the commit and the pull request are written by hand, in the owner's own words;
   RFC 023). Flathub then builds it.
7. **See the version appear:** `scripts/flathub-check.sh X.Y.Z --wait` asks Flathub every 5 minutes, for at most 3
   hours, and exits with 0 when `X.Y.Z` is the newest release listed.

To change the generator the script runs, edit `GEN_COMMIT` and `GEN_SHA256` at the top of `scripts/flathub-update.sh`
in a reviewed commit (the comment there says how). `scripts/flathub-update-test.sh` shows that both scripts refuse what
they must; CI runs it in the `fmt` job.

## Versioning and what the split is for

This repository is **v1**: the iced-based native desktop program, versioned with SemVer (tags have no `v`
prefix). `logolig` carries no GUI-framework dependency on purpose, and the `SettingsStore` trait is the seam
that keeps storage out of the interface code: a front end for another environment, a browser build for
example, could reuse the core with a store of its own. **No such front end is planned**; nothing in the
roadmap or in an RFC schedules one.

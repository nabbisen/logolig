# RFC 051: The crate names match what the user types (`logolig` is the program, `logolig-core` the library; `logolig-app` is retired) — 2.0.0

**Status.** Proposed (architect, 2026-12-20, on the owner's proposal of the same day). **Needs the owner's decision** (a major version, and what happens to `logolig-app` on crates.io): see the review file `.git-exclude/reviewed/crate-rename-proposal-2026-12-20.md`. Not implemented.
**Priority.** P2. **Target.** 2.0.0 (the first change that waits for a major, as `docs/src/development.md` says).
**Author.** Claude (architect)

## Summary
Today a person who wants the program types `cargo install logolig-app`, and gets a program called `logolig`; the crate called `logolig` is a library nobody can install. The owner proposes that the names say what things are:

| Now (1.33.0) | After (2.0.0) |
|---|---|
| `logolig` (library, domain types and image processing) | **`logolig-core`** |
| `logolig-app` (the GUI, program `logolig`) | **`logolig`** (the program: `cargo install logolig`) |
| `logolig-i18n` (dictionaries) | `logolig-i18n` (name kept; depends on `logolig-core`) |
| — | `logolig-app`: retired (see below) |
The program is still called `logolig`; the binary name, the settings, the desktop file, the application id and the worker do not change.

## Evidence (2026-12-20)
- crates.io: `logolig` 345 downloads, `logolig-i18n` 240, `logolig-app` 130; the **only** dependents of `logolig` and `logolig-i18n` are our own `logolig-i18n` and `logolig-app` (reverse-dependency API). `logolig-core` is free (HTTP 404). `cargo install logolig` fails today ("nothing to install": the crate has no program).
- Where the names appear: `Cargo.toml` (workspace dependency `logolig`), three crate manifests, **190** `logolig::` uses in `crates/app` and `crates/i18n`, `.github/workflows/windows-package.yml` (`-p logolig-app`, twice), `README.md` (install line and two badges), `docs/src/{architecture,development}.md`, the MetaInfo URLs (not by crate name), **the Flathub manifest** (`cargo build … -p logolig-app`: the owner's file in Flathub's repository), the AUR packages (they build the whole workspace; to be checked), release notes (old ones stay).

## Why a major version (and not 1.34.0)
`logolig` 1.33.0 on crates.io is a library. A version of `logolig` that is a program removes that library's whole public API, so **it cannot be 1.x** (the project's own rule: public items are not removed or renamed within 1.x; a change that would break that waits for 2.0). `logolig-i18n`'s public type paths change (`logolig::MessageKey` becomes `logolig_core::MessageKey`), so it is 2.0.0 too. The three crates keep one shared version (development.md): **all publish as 2.0.0**; `logolig-core` simply starts at 2.0.0 (crates.io allows it). Existing users of `logolig = "1"` or `logolig-i18n = "1"` are not touched: their requirement never selects 2.x, and the 1.x crates stay as they are (nothing is yanked).

## External design
- `cargo install logolig` installs the program. `cargo add logolig-core` is the library. README, user guide, development guide, badges (`crates.io/crates/logolig`, `docs.rs/logolig-core`) follow. The docs.rs badge of a program crate shows no library documentation; the badge points at `logolig-core`'s documentation, the crates.io badge at `logolig`.
- **`logolig-app` is retired, not deleted** (crates.io cannot delete a published crate). Options for the owner (the review file asks):
  - **R1 (recommended): a last release `logolig-app 2.0.0`**, a stub with a plain description "Renamed to `logolig`: run `cargo install logolig`", a README saying the same, and a program `logolig-app` that prints the same sentence and exits non-zero. Nobody who types the old name is left guessing; no dependency.
  - R2: yank every version: `cargo install logolig-app` then fails with "no matching version", an unexplained error; old lock files keep working.
  - R3: leave it as is: it keeps installing 1.33.0 forever, silently out of date.
- The final 1.x library: no further 1.x release is needed; if the owner wants a pointer, a `logolig 1.33.1`-style README note is possible but is not part of this RFC (it would be a 1.x release of a retired line).

## Internal design
- Package names: `crates/core` → `logolig-core`; `crates/app` → `logolig` (with `[[bin]] name = "logolig"` kept; the package and the binary now agree, so the `[[bin]]` table can go if cargo's default (the package name) gives the same file: the dev checks); `crates/i18n` unchanged name. Workspace dependency `logolig-core = { version = "2", path = "crates/core" }`.
- In Rust sources: `logolig::` → `logolig_core::` (190 places; mechanical, by `cargo fix`-style search and replace, then review of every non-trivial hit, for example strings and doc text that say "logolig" as the product name must stay). **No alias** (`package = "logolig-core"` under the name `logolig`) inside the program: that would make the program's own name and its library dependency the same word, which is the confusion this RFC removes.
- Tests, doc comments, error messages and fixtures that name a crate path are updated; a guard test or a script check lists the package names and the shared version so a later drift fails (RFC 037's version guard is the model).
- CI and packaging: `windows-package.yml` (`-p logolig`), the release procedure (publication order: `logolig-core` → `logolig-i18n` → `logolig`, then the `logolig-app` stub), `docs/src/development.md`, `scripts/` that mention `-p logolig` for the core (the architecture document speaks of `-p logolig (core)`: now `-p logolig-core`).
- **Flathub:** the manifest's build line `-p logolig-app` must become `-p logolig` in the same update pull request (the owner's file). RFC 050's workflow builds the manifest as it is in Flathub's `master`, so **its CI run for the 2.0.0 tag will fail until that line is changed**: this is correct and visible; `flathub-update.sh` must say so plainly instead of leaving the line (a check: if the manifest names `logolig-app` and the tag's workspace has no such package, stop with a message naming the line to change). The owner's pull request changes the line by hand.
- **AUR** (`logolig`, `logolig-bin`): to be read for a `-p` argument; if none, unchanged.
- Microsoft Store: the package builds the program; the version becomes 2.0.0.0 (guarded by the existing script).

## Security considerations
No behavioural change. The risks are supply-chain ones: typosquatting of the retired name (the stub keeps `logolig-app` under the owner's account, so nobody else can take it), the new crate name `logolig-core` must be published by the owner first (to hold it), and the order of publication must keep every dependency resolvable. A rename touches 190 call sites: the whole suite, the Windows run and the real-window checks (the program itself does not change) are the evidence.

## Sequence and cost
After RFC 050 W1 is accepted (it touches the Flathub scripts and workflows too; no concurrent jobs). One job for the rename (mechanical, large diff, gates unchanged), one for the documents and the stub crate, then a release candidate review, the owner's authorization of the major version and of every publication, and the release (including the Flathub pull request by the owner). Release notes: "Upgrade notes" say what library users do (`logolig = "1"` stays valid and unchanged; to move: `logolig-core = "2"` and the new paths).

## Open questions (the owner's)
1. Authorize 2.0.0 for this rename, or wait and bundle it with the next breaking change (RFC 041's `vtracer` is not breaking)?
2. The retirement of `logolig-app`: R1 (stub with a message), R2 (yank) or R3 (leave)?
3. Publish the empty-claim `logolig-core` early? (Not needed; the name is free and a real release soon follows.)

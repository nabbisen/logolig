# RFC 051: The crate names match what the user types (`logolig` is the program, `logolig-core` the library; `logolig-app` is retired) — 1.34.0, a deliberate exception

**Status.** Implemented (1.34.0). Earlier: Accepted (architect, 2026-12-20; the owner's decisions the same day: the release is **1.34.0, not 2.0.0**; `logolig-app` is retired by **R1**, a last stub release). Not implemented. Starts after RFC 050 W1 is accepted (no concurrent jobs).
**Priority.** P2. **Target.** 1.34.0.
**Author.** Claude (architect)

## Summary
Today a person who wants the program types `cargo install logolig-app`, and gets a program called `logolig`; the crate called `logolig` is a library nobody can install. The owner proposes that the names say what things are:

| Now (1.33.0) | After (1.34.0) |
|---|---|
| `logolig` (library, domain types and image processing) | **`logolig-core`** |
| `logolig-app` (the GUI, program `logolig`) | **`logolig`** (the program: `cargo install logolig`) |
| `logolig-i18n` (dictionaries) | `logolig-i18n` (name kept; depends on `logolig-core`) |
| — | `logolig-app`: retired by a last stub release (R1, below) |
The program is still called `logolig`; the binary name, the settings, the desktop file, the application id and the worker do not change.

## Evidence (2026-12-20)
- crates.io: `logolig` 345 downloads, `logolig-i18n` 240, `logolig-app` 130; the **only** dependents of `logolig` and `logolig-i18n` are our own `logolig-i18n` and `logolig-app` (reverse-dependency API). `logolig-core` is free (HTTP 404). `cargo install logolig` fails today ("nothing to install": the crate has no program).
- Where the names appear: `Cargo.toml` (workspace dependency `logolig`), three crate manifests, **190** `logolig::` uses in `crates/app` and `crates/i18n`, `.github/workflows/windows-package.yml` (`-p logolig-app`, twice), `README.md` (install line and two badges), `docs/src/{architecture,development}.md`, the MetaInfo URLs (not by crate name), **the Flathub manifest** (`cargo build … -p logolig-app`: the owner's file in Flathub's repository), the AUR packages (they build the whole workspace; to be checked), release notes (old ones stay).

## A SemVer exception, decided by the owner (accepted risk)
Architect's position (recorded, then overruled by the owner's decision): `logolig` 1.33.0 on crates.io is a library, and a version of `logolig` that is a program removes that library's public API, which the project's own rule forbids within 1.x ("a change that would break that waits for 2.0", `docs/src/development.md`); `logolig-i18n`'s type paths also change (`logolig::MessageKey` → `logolig_core::MessageKey`). Done honestly it is 2.0.0.
**The owner decided on 2026-12-20: 1.34.0**, the three crates keeping one shared version (`logolig-core` therefore starts at 1.34.0). The architect records what that accepts, so that nobody is surprised:
- **Who is hurt:** anyone with `logolig = "1"` or `logolig-i18n = "1"` in a `Cargo.toml` who runs `cargo update`: `logolig` 1.34.0 has no library, so their build fails until they change the name (`logolig-core = "1"`, new paths) and, for i18n, until they take the new `logolig-i18n`. **Known such users: none** (crates.io's reverse-dependency list shows only our own two crates; downloads are 345 / 240 / 130 in total). Unknown private users cannot be excluded. Nothing is yanked, so a pinned lock file or `=1.33.0` keeps working.
- **What we do about it:** the 1.34.0 release notes say it in the first lines of the Upgrade notes ("a deliberate exception to the 1.x promise, because the crate names change; here is what a library user changes"), with the two-line migration; `docs/src/development.md` states the exception where it states the rule; the rename is **the only breaking change in 1.34.0** and is never repeated: the rule stands for everything else.
- The rename is announced in the release notes' Highlights, not only under Upgrade notes.

## External design
- `cargo install logolig` installs the program. `cargo add logolig-core` is the library. README, user guide, development guide, badges (`crates.io/crates/logolig`, `docs.rs/logolig-core`) follow. The docs.rs badge of a program crate shows no library documentation; the badge points at `logolig-core`'s documentation, the crates.io badge at `logolig`.
- **`logolig-app` is retired, not deleted** (crates.io cannot delete a published crate). Options for the owner (the review file asks):
  - **R1 (the owner's choice, 2026-12-20): a last release `logolig-app 1.34.0`**, a stub with a plain description "Renamed to `logolig`: run `cargo install logolig`", a README saying the same, and a program `logolig-app` that prints the same sentence and exits non-zero. Nobody who types the old name is left guessing; no dependency.
  - R2 (not chosen): yank every version: `cargo install logolig-app` then fails with "no matching version", an unexplained error; old lock files keep working.
  - R3 (not chosen): leave it as is: it keeps installing 1.33.0 forever, silently out of date.
- The final 1.x library: no further 1.x release is needed; if the owner wants a pointer, a `logolig 1.33.1`-style README note is possible but is not part of this RFC (it would be a 1.x release of a retired line).

## Internal design
- Package names: `crates/core` → `logolig-core`; `crates/app` → `logolig` (with `[[bin]] name = "logolig"` kept; the package and the binary now agree, so the `[[bin]]` table can go if cargo's default (the package name) gives the same file: the dev checks); `crates/i18n` unchanged name. Workspace dependency `logolig-core = { version = "2", path = "crates/core" }`.
- In Rust sources: `logolig::` → `logolig_core::` (190 places; mechanical, by `cargo fix`-style search and replace, then review of every non-trivial hit, for example strings and doc text that say "logolig" as the product name must stay). **No alias** (`package = "logolig-core"` under the name `logolig`) inside the program: that would make the program's own name and its library dependency the same word, which is the confusion this RFC removes.
- Tests, doc comments, error messages and fixtures that name a crate path are updated; a guard test or a script check lists the package names and the shared version so a later drift fails (RFC 037's version guard is the model).
- CI and packaging: `windows-package.yml` (`-p logolig`), the release procedure (publication order: `logolig-core` → `logolig-i18n` → `logolig`, then the `logolig-app` stub), `docs/src/development.md`, `scripts/` that mention `-p logolig` for the core (the architecture document speaks of `-p logolig (core)`: now `-p logolig-core`).
- **Flathub:** the manifest's build line `-p logolig-app` must become `-p logolig`. `flathub-update.sh` makes that replacement itself, in the same mechanical step as the `tag:` and `commit:` lines (only when the manifest has the old line and the package `logolig-app` of the tag is not the program: the program is the package that has the binary `logolig`, i.e. a `Cargo.toml` with `name = "logolig-app"` and a `[[bin]]` named `logolig`; the retired stub of 1.34.0 has the same package name and no such binary, so "a package of that name exists" is not the rule: corrected 2026-12-22, job D1 of RFC 053, after the first real run built the stub), and names it in the report and shows it in the patch, so RFC 050's workflow produces the whole update. (First written as a refusal; that would have made the workflow fail for this release by design: corrected on 2026-12-21, job N3.) The manifest otherwise stays the owner's; the owner reads the diff.
- **AUR** (`logolig`, `logolig-bin`): to be read for a `-p` argument; if none, unchanged.
- Microsoft Store: the package builds the program; the version becomes 1.34.0.0 (guarded by the existing script).

## Documents and commands that name a crate: corrected as part of the work (required, not optional)
A document or command that names a crate by its old name says something false after the rename. Correcting them is a **required part of the change**, and the job is not done while any remains. **In scope (live files):** `README.md` (install line, badges, any link to the crates), `docs/src/*.md` (`development.md`, `architecture.md`, `functional-spec.md`, and any other that names `logolig-app` or the library as `logolig`; the user guide if it names a crate), `packaging/` text, `.github/workflows/*.yml`, `scripts/*` and the commands in them (`-p logolig-app`, `-p logolig` meaning the core), crate descriptions and READMEs inside `crates/*`, doc comments and error texts that name a crate path, and the release procedure text (publication order). **Not changed (history):** older release notes, the done RFCs and their handoffs, the `ROADMAP.md` entries of past releases, `docs/src/architecture.md`'s version-history rows. **Proof:** a check (a test or a script run in CI, by the layout rule) that fails when a live file names `logolig-app`, or runs `-p logolig` for the core, outside a short named list (the stub crate itself, the release notes of 1.34.0 and later, and the history above), so a later edit cannot bring the old name back. The rule of 1.x and its wording are **not** touched, and no sentence about the exception is added to `development.md` (the release notes carry it).

## Security considerations
No behavioural change. The risks are supply-chain ones: typosquatting of the retired name (the stub keeps `logolig-app` under the owner's account, so nobody else can take it), the new crate name `logolig-core` must be published by the owner first (to hold it), and the order of publication must keep every dependency resolvable. A rename touches 190 call sites: the whole suite, the Windows run and the real-window checks (the program itself does not change) are the evidence.

## Sequence and cost
After RFC 050 W1 is accepted (it touches the Flathub scripts and workflows too; no concurrent jobs). One job for the rename (mechanical, large diff, gates unchanged), one for the documents and the stub crate, then a release candidate review, the owner's authorization of the tag and of every publication, and the release (including the Flathub pull request by the owner). Release notes: the first lines of "Upgrade notes" say what library users do (a pinned `logolig = "=1.33.0"` keeps working; to move: `logolig-core = "1"` and the new paths).

## Decisions (the owner, 2026-12-20)
1. The release is **1.34.0** (a deliberate SemVer exception, recorded above).
2. `logolig-app` is retired by **R1**.
3. **The 1.x rule stays (option A)**: the rename is the one recorded exception, minimal and optimized, with clear release notes in 1.34.0 (the owner, 2026-12-20: "the crate name change is optimized and minimum, so it can be alive with clear release notes"). The 41 unused keys and the deprecated items stay until 2.0. **The exception is told in the release notes only** (the owner: no sentence about it in `docs/src/development.md`; the change log and the release notes carry it). The rule's wording is not touched. The corrections of crate names in documents and commands are **required**: see the section "Documents and commands that name a crate".
4. (Open, small) `logolig-core` is published by the normal release, not early.

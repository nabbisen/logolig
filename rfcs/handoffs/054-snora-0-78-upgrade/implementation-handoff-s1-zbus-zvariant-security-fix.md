# Developer Handoff — RFC 054 / security, job S1: the `zbus` and `zvariant` advisories (lockfile only; first, before everything else)

Role and rules as always (commits on `main`, chained gates with status tested, `git log origin/main..` before push, relative `cd`, CI green, **no tag, no release, no publication, no workflow run that can reach `publish`**; stage specific files only; the architect works in the same tree).

## Why this goes first
`cargo audit` (the job `audit` of `ci.yml`, a failing gate, with a fresh advisory database on every run) reports **three new advisories on our lockfile**, published 2026-12-26 and 2026-12-29:
- **RUSTSEC-2026-0724** and **RUSTSEC-2026-0740**: `zbus 5.19.0`, a D-Bus message can cut the program off from D-Bus (and, for 0740, use up its memory). Fixed in `zbus >= 5.19.2` (the first needs 5.19.1; the second 5.19.2).
- **RUSTSEC-2026-0741**: `zvariant 5.15.1`, untrusted data can use up memory or cause a panic. Fixed in `zvariant >= 5.15.2`.
`zbus` reaches us twice: through **`mundy` ← `iced_winit`** (iced's default Linux theme detection, which our `iced::system::theme_changes()` uses) and through **`ashpd` ← `rfd`** (the XDG portal behind our **file chooser and Save dialogs**). Severity "medium 5.5" (a process on the user's session bus would be needed), and the Flatpak bus is filtered, but the owner's rule is that security comes first, and **the next push to `main` turns CI red** on the `audit` job unless this lands.
The architect's dry run: `cargo update --dry-run -p zbus -p zvariant` changes exactly four packages: `zbus 5.19.0 → 5.19.2`, `zbus_macros 5.19.0 → 5.19.2`, `zvariant 5.15.1 → 5.15.2`, `zvariant_utils 4.2.0 → 4.2.1`. Nothing else.

## The job (one commit, `Cargo.lock` only)
1. `cargo update -p zbus -p zvariant`. **Look at the diff of `Cargo.lock` before committing**: it must be exactly those four packages (if anything else moved, stop and say what). No `Cargo.toml` change, no code change, no `[patch]`, no new `ignore` in `.cargo/audit.toml`.
2. Gates (chained, status tested): `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (the whole workspace, **not** `--bin logolig`: the worker tests need the program built by the package's integration tests), `cargo audit` (**must now show none of the three advisories**; the `adler` unmaintained warning and anything that was there before may remain: list what remains and say it is unchanged), `scripts/check-rfcs.sh`, `scripts/crate-names.sh check`.
3. **A real-window look at the two paths that use `zbus`**, short and with your own eyes (isolated config directory as the notes say): start the program, open the file chooser (the portal) and cancel it; change the theme (System) and see that the program still follows the desktop's colour scheme if the session offers one. Say what you saw. This is not U2; it is one minute and the only place `zbus` runs.
4. CI green on the commit (the `audit` job included). **Do not push anything else with it.**

Report: `.git-exclude/review-request/rfc-054-s1/README.md` (report only its path). Keep it short: the four lines of the lock diff, the `cargo audit` before and after, what you saw in step 3, the CI run id.

## Not in scope
A release (the owner decides whether a patch release 1.34.1 carries this: the architect asks), the snora upgrade (job U1 follows S1), `iced`'s own features (turning `linux-theme-detection` off is a separate decision: it would stop the program following the desktop's colour scheme).

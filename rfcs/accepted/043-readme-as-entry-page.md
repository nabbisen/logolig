# RFC 043 — The README becomes the entry page; the rest moves to the documentation

**Status.** Accepted (architect, 2026-12-07; the owner reported on 2026-12-07 that the README is old, stale or wrong in parts and too large, and asked that it be rebuilt as the entry for a visitor who may become a user, with the other content going to the documentation). Not implemented.
**Priority.** P2
**Target version.** 1.32.0 (documentation only; it also changes what crates.io shows for the three crates, which is why it rides a release)
**Touches.** `README.md`, `docs/src/` (one new user guide, one new development guide, additions to two existing files), the passages that point into the README (`docs/src/functional-spec.md` ~342, `docs/src/ui-a11y.md` ~279, `docs/src/architecture.md` ~226, the comment in `crates/i18n/tests/interface_size.rs:37`), `scripts/check-rfcs.sh` and its test (one new check), `ROADMAP.md`.

## Evidence (architect, 2026-12-07, `README.md` at `593e2c6`)

- **420 lines, 17 sections.** A visitor who wants to know what Logolig is, how to get it and whether to trust it reads 40 lines before the first install command and then meets a manual: keyboard shortcuts, Interface size, "State is never conveyed by color alone", a full web-manifest reference, a monochrome-output recipe with a CSS diff, a language section, a test-suite essay with the names of internal test levels and `KNOWN` lists, and the plan for a v2 branch.
- **Most of that text already has a home** in `docs/src/`: persisted settings (`functional-spec.md` §13), notifications and the transparency warning (§10), internationalisation (§11), accessibility and keyboard (§14, `ui-a11y.md`), the output set and the HTML snippet (`export-spec.md`), the layout and release history (`architecture.md`). Two copies drift: the README and the specification already disagree in small ways each time a release changes one of them (RFC 018 and RFC 040 both had to edit the same sentence in three files).
- **Stale or wrong in the README now:**
  - the install section names only the source build and crates.io; **Flathub is missing** (the application is on Flathub; the appstream entry answers at `flathub.org/api/v2/appstream/io.github.nabbisen.Logolig`);
  - "since v1.6.0", "since v1.8.0", "for v1.8", "v1.8.x can lift this limitation" (history in a user's page; the project is at 1.31);
  - the Tests section describes "focused `update()` smoke tests for navigation, settings changes, history, and drag/drop state" for the app crate, which is a small part of 544 tests and the wrong summary of them;
  - "SVG monochrome is not yet supported … a future release may go raster → grayscale → re-vectorize" (to be checked against the code and the roadmap before it is repeated anywhere);
  - twelve badges, three of them the same "Documentation" label;
  - "Requires Rust 1.90" before the first install command, though Flathub users need no Rust;
  - "Running without installing" repeats the source build.
  Each item above is a **claim to re-verify** by the dev, not a finding to copy: the dev checks every sentence that is moved against the code or the specification, and reports the ones that were wrong.

## Decision (architect)
**What the README is.** The page a stranger reads in under two minutes: **what it is and why it exists; what it looks like; how to install it (Flathub, crates.io, from source; Windows and macOS stated honestly as "builds from source; not tried by a person"); the shortest use (four steps); what you get (the file list, one screen); what it never does (no upload, no network); where to read more; how to contribute; the licence.** Nothing that changes with a release except the install commands and the screenshot. **Budget: at most 120 lines** (the 1.31 README is 420), no history, no version numbers except the Rust version in the source build line, no test or architecture detail.

**Where the rest goes (one copy of each, never two):**

| Passage in today's README | Destination |
| --- | --- |
| Usage (the five steps in full, JPEG, file-type-by-content, limits), Customize and Settings summary, Interface size and display scaling, keyboard and shortcuts, "state is never conveyed by colour alone" | new `docs/src/user-guide.md`: **how to use Logolig**, short, in the order of the screens, linking to `functional-spec.md` and `ui-a11y.md` for the rules instead of repeating them |
| Settings persistence (the three file locations, hand-editing, reset, save-failure toast) | `functional-spec.md` §13 (it lists what is stored, not where), referenced by the user guide |
| Transparency audit and the Checker view | `functional-spec.md` §10 and §7 where they already are; delete the README copy if the specification says the same |
| What gets written, the web manifest fields and colour-input rules, the monochrome set and the `<head>` recipe (the diff and the CSS mask) | `export-spec.md` (new sections, short; the recipes are the user-facing part and stay, the rationale paragraphs that repeat the spec go) |
| Language and how a language is added | the user-facing half to `user-guide.md` (one short section); how to add a language (the TOML file and the `Locale` variant) to the new development guide |
| Layout, Maintainers (RFCs), Tests (gates, the three test levels, headless fonts), Versioning (v1 and the planned v2) | new `docs/src/development.md`: **how to build, test and contribute**, with the architecture link first |

**A guard.** `scripts/check-rfcs.sh` (it already checks links in the README and docs) gets one more check: `README.md` has at most 120 lines, with a test in `scripts/check-rfcs-test.sh` for both outcomes. A page that is the entry stays an entry.

## Jobs

**R1 — one handoff, two commits (the dev issues the move map first).**
1. **Map.** Before editing, a table in the report: every H2/H3 of the current README → its destination (a file and a heading) → "moved", "merged into an existing passage" (say which, and what was dropped as a duplicate) or "deleted" (say why), and the list of passages found stale or wrong.
2. **Commit 1: the documentation receives its content.** `user-guide.md`, `development.md`, the additions to `export-spec.md` and `functional-spec.md`; nothing is removed from the README yet. Links are checked by `scripts/check-rfcs.sh`. The file tree in `docs/src/architecture.md` (line ~18) lists the two new files.
3. **Commit 2: the README is replaced**, the passages that pointed into the README now point to their new home (the four places in "Touches"), the guard is added. The screenshot and the logo stay. The three "Documentation" badges become one (the `logolig-app` page); no new badge is added.
4. **Reviewed against the evidence:** a diff of word-level content shows nothing user-relevant lost (the architect checks the map against the old text), and the README renders on GitHub and, for the crates.io path rewrite (RFC 033 notes root-relative paths), the dev lists every link and image in the new README and checks that each is root-relative or absolute.

**R2 — after the release (owner and architect, small).** The published page of the crates is looked at once after 1.32.0 (README rendering for all three crates, which each carry the same `readme`), and the Flathub page text is compared with the README's first paragraph so that the two tell the same story.

## Not in scope
Changing what the application does or says; rewriting the specification; translating the README; a documentation site (the `docs/src` files stay plain Markdown read on GitHub); changing the three crates' `readme` field.

## Risk
Content lost by moving: the map and the architect's check cover it. Links that break on crates.io: the existing rule (root-relative paths; crates.io rewrites them to `github.com/…/raw/HEAD/…`) is kept, and the link check runs in CI. A README that is short but wrong is worse than a long one: every sentence that stays is checked against the code.

# Developer Handoff — RFC 049, job S1: "Save all", the save pictogram, and the file name on the Converting screen

Role and rules as always (commits on `main`, gates chained with `&&` and their exit status tested before commit and push, the last line of each gate log read, `git log origin/main..` before every push, relative `cd`, wait for CI on each commit, a check skipped locally is not a pass, no tag, no release, **no real-window run**). Governing RFC: [RFC 049](../../accepted/049-save-not-download-offline-wording.md); read it first. A small job. It runs before the rest of the 1.33.0 real-window pass, which will use the new binary.

## 1. The words (crates/i18n only for text)
- `result_download_all_button`: EN **"Save all (ZIP)"**, JA **「すべて保存 (ZIP)」**; `shortcut_download_all`: EN **"Save all (ZIP)"**, JA **「すべて保存（ZIP）」**. `result_download_one` stays.
- The `MessageKey` variants keep their names; add a doc comment on `ResultDownloadAllButton` and `ShortcutDownloadAll` saying the name is historical and the text says "Save all". No other change in `crates/core`.
- **The guard** (a test in the place the i18n tests live, by the layout rule): no value of `en.toml` or `ja.toml` contains `download`, `upload` (any case) or 「ダウンロード」, 「アップロード」, except an entry on a named exemption list with its reason (empty now). Show it red first against the old strings.
- Update every test that asserts the old strings (list them).

## 2. The pictogram
`ui/result_view.rs` (the two sites): `lucide::Download` → `lucide::Save`. The headless pictures that show the footer or a card's save button change: **count and list them** (expected: the Result screen only), and show before/after crops at the default size and at 360 × 480, EN and JA (the button's width changes with the text: confirm nothing is cut, the 44 px high rule of RFC 036/ui-a11y holds, and the layout guards still pass). Say if the icon is not in the bundled font.

## 3. The Converting screen's file name
`ui/converting.rs`: the sub-line names the file **being loaded** (`state.source_path`, the file name only), not `state.source_asset`. With no source path the "please wait" line stays. Tests (state or view level, as the existing ones): a previous result is on screen, a new load starts: the sub-line names the new file; the same after Cancel is not shown (screen gone); a raster file in its in-process phase names the same file. Red first (the old code names the old file). The standard Converting pictures: say whether they change (the matrix has one source).

## 4. Documents
Update, with the same wording: `README.md` (text at the "Save one file, or …" step, and the screenshot's alternative text: **do not touch the image file**), `docs/src/user-guide.md`, `docs/src/functional-spec.md` (the table rows, the footer line, the shortcut line), `docs/src/ui-a11y.md` (the lines naming the button and the shortcut), `docs/src/export-spec.md` (the heading `ZIP bundle ("Download all")` → `("Save all")`: check that no anchor link to it breaks), the module comments in `result_view.rs`, `result.rs`, `result_middle.rs` that name the button. **Leave alone:** old release notes, the historical rows of version tables, the 1.28.0 MetaInfo entry's text (it describes that release), internal names (`DownloadAllRequested`, `download.rs`: not user-visible).
Add to `docs/release-notes/1.33.0.md` (you may edit it in this job; no RFC numbers): under the interface changes, two plain bullets: the button and the shortcut line now say "Save all (ZIP)" (「すべて保存 (ZIP)」) and show a save pictogram because the program is offline and nothing is downloaded; and the Converting screen now names the file being loaded, not the previous one. Re-count the Linux tests in the notes.

## 5. Not in this job
The README/MetaInfo screenshot image (the architect retakes it in the real window), the MetaInfo screenshot URL, version, tag, Windows run, `rfcs/`, `ROADMAP.md`, anything in `crates/core` other than the two doc comments.

## Evidence, gates
Red first for the guard and for the Converting name; mutations: the old label back (guard red); the Converting line using `source_asset` again (red); the old icon (is there a test that can see it? if not, say so, a picture difference is the evidence). Gates as in R6 (fmt, clippy `-D warnings`, tests `--no-fail-fast` (base 729), MSRV 1.90, audit 0 and 10, doc, `check-rfcs.sh`, `flathub-update-test.sh` with shellcheck, Windows `check --all-targets --target x86_64-pc-windows-gnu`, CI green). After the runs: no stray process.

## Prohibited
`unsafe`; `#[allow]`; a new dependency; weakening a test; touching `crates/core` code; the image file; a real-window run; version, tag, release.

## Delivery
`.git-exclude/review-request/rfc-049-s1/README.md` (report only its path): the commit(s) and CI, the strings before and after, the red-first output, the mutations, the picture counts and crops, the tests changed one by one, the documents changed, and what you could not test.

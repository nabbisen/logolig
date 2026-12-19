# RFC 049: "Save", not "Download": the wording and the icon of an offline application

**Status.** Implemented (1.33.0). Earlier: Accepted (architect, 2026-12-19, on the owner's finding the same day: "There is a button saying 'download'. This is an offline-first app declared clearly. We must not make users misunderstand or worried.").
**Target version.** 1.33.0 (before the tag; the owner may move it)
**Author.** nabbisen / Claude
**Created.** 2026-12-19

## Summary
The Result screen's footer button and its keyboard-shortcut line say **"Download all (ZIP)"** (Japanese: 「すべてダウンロード (ZIP)」), and both save buttons carry the **download pictogram** (an arrow into a tray). Logolig works offline and sends nothing anywhere: the button writes a ZIP file to a folder the user chooses. "Download" means fetching from a network, so the word can make a user wonder what is being fetched, from where, and whether the program is online. The single-file button already says "Save". This RFC makes the whole interface say "Save" and show a save pictogram, and adds a guard so that no word of the interface implies a network.

## Background
- The project is declared offline-first (functional specification, "Offline operation"; the README). The word appears in exactly two strings per language (`result_download_all_button`, `shortcut_download_all`); `result_download_one` is already "Save" / 「保存」. A search of the English and Japanese dictionaries for download, upload, online, internet, network, server, cloud, fetch, sync found nothing else that speaks of a network ("browser", "web manifest", "install a desktop portal" describe the outputs or the system, not the program).
- The icon (`lucide::Download`) is used for both save buttons (`ui/result_view.rs`).
- The word is also in the README (text and the screenshot's alternative text and the screenshot itself), the user guide, the functional specification, the accessibility document, the export specification's heading, and the MetaInfo screenshot (the image is the Result screen with the button).

## External design
- **"Download all (ZIP)" → "Save all (ZIP)"; 「すべてダウンロード (ZIP)」 → 「すべて保存 (ZIP)」**; the shortcut line the same (「すべて保存（ZIP）」 with the full-width parentheses it has now). The per-card "Save" / 「保存」 is unchanged, so the two buttons now read as one pair.
- **Both buttons show `lucide::Save` (the floppy-disk pictogram) instead of `lucide::Download`.** A pictogram whose meaning is "to this device" is conventional for saving a file; the label carries the meaning either way. (Architect's decision under the owner's philosophy; the owner may veto it when the pictures are shown.)
- Nothing else in the interface changes. Messages after a save already say "Exported" and where the file was written.

## Internal design
- The public `MessageKey` variants `ResultDownloadAllButton` and `ShortcutDownloadAll` keep their names (a public item is never renamed in 1.x); a doc comment on each says the name is historical and the text is "Save all".
- **A guard (test):** no value of the English or Japanese dictionary contains "download", "upload" or the Japanese 「ダウンロード」, 「アップロード」, except a named exemption with its reason (none now). It fails when a later string brings the word back.
- Tests that assert the old strings change with them; the standard pictures that show the footer change (the Result screen only): counted and listed.
- Documents that name the button are updated (the old release notes and the historical rows of the version tables stay: they describe what was).

## A second finding on the same screen (the Converting screen)
Seen in a real window (R7): while a new file loads over a result, the Converting screen says "Source: <the old file's name>": `ui/converting.rs` shows `state.source_asset`, which is still the previous file until the new one has been read. It says the program converts the file the user just left. It must name the file that is being loaded (`state.source_path`, set when the load starts); with no name it keeps the "please wait" line.

## Security considerations
None. Text and a pictogram.

## Open questions
None blocking. The MetaInfo and README screenshot show the old button: the architect retakes it in the real-window pass (a stable URL at the tag), and the dev does not touch it.

//! Every `MessageKey` is used, deprecated, or deliberately kept (RFC 016, job K4).
//!
//! `MessageKey` is a public, exhaustive enum of the published `logolig-core` crate, so removing a
//! variant is a SemVer break (1.x keeps them; removal is on the 2.0 list). The compiler never
//! reports an unused variant of a public enum, so this test does: a variant must be named in the
//! application's or the core crate's code (comments and strings do not count), or carry
//! `#[deprecated]`, or be on `UNUSED_UNTIL_2_0`. A new key that nothing uses fails until it is
//! used or listed; a listed key that has come into use fails until it is taken off the list.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::hardcoded_literals::without_inline_tests;
use super::lexer::scan;
use super::sources::{is_test_path, literal_test_paths, relative_to, rust_sources};

/// Keys no screen uses today, kept only for SemVer. Each group has its own reason; delete the
/// group with the keys at 2.0.
const UNUSED_UNTIL_2_0: &[(&[&str], &str)] = &[
    (
        &[
            "AdvancedTitle",
            "AdvancedBlurb",
            "SectionSvg",
            "SectionSvgBlurb",
            "SectionFiles",
            "SectionFilesBlurb",
            "SectionPngSizes",
            "SectionPngSizesBlurb",
            "SectionIcoSizes",
            "SectionIcoSizesBlurb",
            "GroupWhatToExport",
            "GroupExtras",
            "GroupRenderingQuality",
            "GroupAppPreferences",
        ],
        "headings and blurbs of earlier Advanced and Customize layouts: no screen names them (the J23 texts have their own keys)",
    ),
    (
        &[
            "SectionLanguage",
            "SectionLanguageBlurb",
            "LanguageEnglish",
            "LanguageJapanese",
            "LanguageSystemDefault",
            "SettingsTitle",
            "SidebarLabelSettings",
            "TooltipLanguage",
            "TooltipTheme",
        ],
        "texts of the earlier language and theme pop-ups and the settings title: the Settings page and the side bar use other keys",
    ),
    (
        &[
            "ChangeFileButton",
            "SizeAddButton",
            "SizeChipRemove",
            "SizeInputPlaceholder",
            "EmptySetLabel",
            "CloseButton",
            "ExportButton",
            "ToggleAdvancedButton",
            "ToggleThemeButton",
            "EditRepickButton",
            "IncludeIcoLabel",
            "TooltipAdvanced",
            "TooltipClose",
        ],
        "labels, tooltips and placeholders of controls that were replaced or removed",
    ),
    (
        &[
            "ToastExportBody",
            "ToastIcoSizeAlreadyInSetBody",
            "ToastIcoSizeOutOfRangeBody",
            "ToastInvalidColorTitle",
            "ToastInvalidColorBody",
        ],
        "notices that no code raises any more (the size and colour checks use other keys)",
    ),
    (
        &[
            "DropZoneInstruction",
            "PreviewNoSource",
            "PreviewCheckerLabel",
        ],
        "texts of earlier screens (the drop zone, the empty preview, the checker caption)",
    ),
];

/// The text of `enum MessageKey` in `src`, from its first word to its closing brace.
fn enum_body(src: &str) -> &str {
    let start = src.find("pub enum MessageKey").expect("the enum");
    let body = &src[start..];
    // The closing brace is the only `}` in the first column; `\n}` is found with `\n` and `\r\n`.
    &body[..body.find("\n}").expect("the end of the enum")]
}

/// The variants of `enum MessageKey` in `src`, each with whether it is `#[deprecated]`.
fn variants(src: &str) -> Vec<(String, bool)> {
    let body = enum_body(src);
    let (mut out, mut deprecated) = (Vec::new(), false);
    for line in body.lines().map(str::trim) {
        if line.starts_with("#[deprecated") {
            deprecated = true;
        }
        if let Some(name) = line.strip_suffix(',')
            && !name.is_empty()
            && name.chars().all(|c| c.is_ascii_alphanumeric())
            && name.starts_with(|c: char| c.is_ascii_uppercase())
        {
            out.push((name.to_string(), deprecated));
            deprecated = false;
        }
    }
    out
}

/// The identifiers of the code of `sources` (no comments, no strings, no inline tests).
fn identifiers<'a>(sources: impl IntoIterator<Item = &'a str>) -> HashSet<String> {
    let mut set = HashSet::new();
    for src in sources {
        let code = scan(without_inline_tests(src)).code;
        for word in code.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
            if !word.is_empty() {
                set.insert(word.to_string());
            }
        }
    }
    set
}

/// (keys nothing uses and nothing excuses, listed keys that are used or do not exist).
fn check(
    variants: &[(String, bool)],
    used: &HashSet<String>,
    listed: &HashSet<&str>,
) -> (Vec<String>, Vec<String>) {
    let unexcused = variants
        .iter()
        .filter(|(name, deprecated)| {
            !used.contains(name) && !deprecated && !listed.contains(name.as_str())
        })
        .map(|(name, _)| name.clone())
        .collect();
    let stale = listed
        .iter()
        .filter(|name| {
            let known = variants.iter().find(|(v, _)| v == *name);
            known.is_none() || used.contains(**name)
        })
        .map(|name| name.to_string())
        .collect();
    (unexcused, stale)
}

/// The sources the keys may be used in: the application and the core crate, not their tests, and
/// not `message_key.rs` itself.
fn code_files() -> Vec<PathBuf> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = rust_sources(&manifest.join("src"));
    out.extend(rust_sources(&manifest.join("../core/src")));
    out.retain(|path| path.file_name().is_none_or(|name| name != "message_key.rs"));
    out
}

fn listed() -> HashSet<&'static str> {
    UNUSED_UNTIL_2_0
        .iter()
        .flat_map(|(keys, _)| keys.iter().copied())
        .collect()
}

#[test]
fn every_message_key_is_used_deprecated_or_listed() {
    let key_src = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/src/message_key.rs"),
    )
    .expect("message_key.rs");
    let texts: Vec<String> = code_files()
        .iter()
        .map(|p| std::fs::read_to_string(p).expect("a source file"))
        .collect();
    let used = identifiers(texts.iter().map(String::as_str));
    let all = variants(&key_src);
    assert!(all.len() > 100, "the enum was read: {} variants", all.len());
    let (unexcused, stale) = check(&all, &used, &listed());
    assert!(
        unexcused.is_empty(),
        "MessageKey variants that nothing uses (use them, mark them #[deprecated], or list them in \
         UNUSED_UNTIL_2_0 with a reason):\n{}",
        unexcused.join("\n")
    );
    assert!(
        stale.is_empty(),
        "UNUSED_UNTIL_2_0 lists keys that are used or no longer exist (take them off):\n{}",
        stale.join("\n")
    );
}

#[test]
fn every_group_of_the_list_has_a_reason_and_no_key_twice() {
    let mut seen = HashSet::new();
    for (keys, reason) in UNUSED_UNTIL_2_0 {
        assert!(!keys.is_empty() && !reason.is_empty());
        for key in *keys {
            assert!(seen.insert(*key), "{key} is listed twice");
        }
    }
}

/// The guard can fail, both ways, on a small enum: a new unused key is reported; a listed key that
/// is used (or gone) is reported; a deprecated or listed one is not.
#[test]
fn the_check_fails_for_a_new_unused_key_and_for_a_stale_entry() {
    let enum_src = "pub enum MessageKey {\n    Used,\n    Reserved,\n    #[deprecated(note = \"x\")]\n    Old,\n    Fresh,\n}\n";
    let all = variants(enum_src);
    assert_eq!(
        all,
        vec![
            ("Used".into(), false),
            ("Reserved".into(), false),
            ("Old".into(), true),
            ("Fresh".into(), false)
        ]
    );
    let used = identifiers(["fn f() { let _ = MessageKey::Used; /* Fresh */ let _ = \"Fresh\"; }"]);
    // Fresh is named only in a comment and a string: not used.
    let (unexcused, stale) = check(&all, &used, &HashSet::from(["Reserved"]));
    assert_eq!(unexcused, vec!["Fresh".to_string()]);
    assert!(stale.is_empty());
    // A listed key that is used, and a listed key that does not exist.
    let (_, stale) = check(&all, &used, &HashSet::from(["Reserved", "Used", "Gone"]));
    let mut stale = stale;
    stale.sort();
    assert_eq!(stale, vec!["Gone".to_string(), "Used".to_string()]);
}

/// The end of the enum is found whatever the line ending of the file is: a Windows checkout of a
/// repository without `.gitattributes` has `\r\n` (the K4 test failed there, RFC 037 B1).
#[test]
fn the_enum_is_found_with_unix_and_with_windows_line_endings() {
    let lf = "use x;\n\npub enum MessageKey {\n    Used,\n    #[deprecated(note = \"x\")]\n    Old,\n}\n\nimpl MessageKey {}\n";
    let crlf = lf.replace('\n', "\r\n");
    for (name, src) in [("LF", lf), ("CRLF", crlf.as_str())] {
        let body = enum_body(src);
        assert!(
            body.starts_with("pub enum MessageKey {"),
            "{name}: starts at the enum"
        );
        assert!(!body.contains("impl"), "{name}: stops at the closing brace");
        assert_eq!(
            variants(src),
            vec![("Used".to_string(), false), ("Old".to_string(), true)],
            "{name}: the variants"
        );
    }
}

/// Controls on the real tree (RFC 039): the walk reads known production files of both crates, and
/// reads no file that the shared rule calls test code (a key named only in a test must not count as
/// used).
#[test]
fn the_walk_includes_production_files_of_both_crates_and_no_test_file() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let (app, core) = (manifest.join("src"), manifest.join("../core/src"));
    let files = code_files();
    let relative: Vec<&Path> = files
        .iter()
        .map(|p| relative_to(p, &[&app, &core]).expect("under a source root"))
        .collect();
    for known in ["app/toast.rs", "ui/drop_zone.rs", "services/exporter.rs"] {
        assert!(
            relative.iter().any(|p| *p == Path::new(known)),
            "the walk does not include {known}: a key used there would be reported unused"
        );
    }
    let tests: Vec<_> = relative.iter().filter(|p| is_test_path(p)).collect();
    assert!(tests.is_empty(), "the walk returned test code: {tests:?}");
    // The same, by literal names: this does not ask the rule, so it fails if the rule stops working.
    let literal = literal_test_paths(&relative);
    assert!(
        literal.is_empty(),
        "the walk returned test code by name: {literal:?}"
    );
    assert!(
        files
            .iter()
            .all(|p| p.file_name().is_none_or(|n| n != "message_key.rs")),
        "message_key.rs defines the keys and is not a use"
    );
}

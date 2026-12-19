//! The interface never speaks of a network (RFC 049): Logolig works offline and sends nothing anywhere,
//! so no text of the program may say "download" or "upload" (the writing of a file to the user's own
//! folder is "save"). The files are read as text: every value of both dictionaries is checked, not only
//! the ones a screen shows today.

use std::collections::BTreeMap;

/// Words that imply a network, in lower case; the Japanese ones are written as they appear.
const NETWORK_WORDS: [&str; 4] = ["download", "upload", "ダウンロード", "アップロード"];

/// An entry that may keep such a word, as (language, key, the reason). None now: the word is
/// not needed by any text. A later text that needs it adds a line here with its reason, in review.
const EXEMPT: [(&str, &str, &str); 0] = [];

fn values(file: &str) -> BTreeMap<String, String> {
    let path = format!("{}/locales/{file}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).expect("the locale file is readable");
    let table: toml::Table = text.parse().expect("the locale file parses");
    table
        .into_iter()
        .filter_map(|(key, value)| value.as_str().map(|text| (key, text.to_owned())))
        .collect()
}

fn offenders(language: &str, file: &str) -> Vec<String> {
    values(file)
        .into_iter()
        .filter(|(key, _)| !EXEMPT.iter().any(|(l, k, _)| *l == language && *k == key))
        .filter(|(_, text)| {
            let lower = text.to_lowercase();
            NETWORK_WORDS.iter().any(|word| lower.contains(word))
        })
        .map(|(key, text)| format!("{language} {key} = {text:?}"))
        .collect()
}

#[test]
fn no_english_text_speaks_of_a_download_or_an_upload() {
    let found = offenders("en", "en.toml");
    assert!(
        found.is_empty(),
        "the interface is offline; say \"save\": {found:#?}"
    );
}

#[test]
fn no_japanese_text_speaks_of_a_download_or_an_upload() {
    let found = offenders("ja", "ja.toml");
    assert!(
        found.is_empty(),
        "the interface is offline; say \"保存\": {found:#?}"
    );
}

#[test]
fn the_guard_can_see_a_word_and_both_files_have_values() {
    // The calibration of the checks above: a text with the word is found, and the files are not empty.
    for (language, file) in [("en", "en.toml"), ("ja", "ja.toml")] {
        assert!(
            values(file).len() > 150,
            "{language}: the dictionary was not read"
        );
    }
    let sample = "Download all";
    let lower = sample.to_lowercase();
    assert!(NETWORK_WORDS.iter().any(|word| lower.contains(word)));
    assert!("すべてダウンロード".contains(NETWORK_WORDS[2]));
}

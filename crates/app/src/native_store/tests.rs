//! Tests for the text and the `source` of `NativeStoreError` (RFC 042, D1).
//!
//! `app-json-settings` 2.7 added two variants to `ConfigError` (`InvalidPathComponent`, `Platform`).
//! The texts of the three older variants are pinned here as they were before, and the two new ones
//! must say what the library says. Real library errors are used where the library makes them
//! (a missing file, a damaged file, a file name with a path in it); `Platform` is built directly
//! (the enum is public; the library makes it only when the platform folder cannot be found).

use super::*;

use std::error::Error;
use std::path::PathBuf;

/// A new, empty folder under the system temporary folder, removed at the end of the test.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "logolig-native-store-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the scratch folder can be made");
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn manager(dir: &Scratch) -> ConfigManager<PersistedSettings> {
    ConfigManager::new()
        .with_root_dir(dir.0.clone())
        .with_filename("settings.json")
}

#[test]
fn the_io_text_and_source_are_as_before() {
    let dir = Scratch::new("io");
    let err = manager(&dir).load().expect_err("no file there");
    let ConfigError::Io(inner) = &err else {
        panic!("expected Io, got {err:?}")
    };
    let want = format!("settings I/O error: {inner}");
    let e = NativeStoreError(err);
    assert_eq!(e.to_string(), want);
    assert!(e.source().is_some(), "Io has an inner error");
}

#[test]
fn the_deserialize_text_and_source_are_as_before() {
    let dir = Scratch::new("deserialize");
    std::fs::write(dir.0.join("settings.json"), "{ this is not json").expect("write");
    let err = manager(&dir).load().expect_err("damaged file");
    let ConfigError::Deserialize(inner) = &err else {
        panic!("expected Deserialize, got {err:?}")
    };
    let want = format!("settings deserialize error: {inner}");
    let e = NativeStoreError(err);
    assert_eq!(e.to_string(), want);
    assert!(e.source().is_some(), "Deserialize has an inner error");
}

#[test]
fn the_serialize_text_and_source_are_as_before() {
    // The library makes `Serialize` only when a value cannot be written as JSON; PersistedSettings
    // always can, so the variant is built from a real serde_json error taken from a failed load.
    let dir = Scratch::new("serialize");
    std::fs::write(dir.0.join("settings.json"), "[1,").expect("write");
    let ConfigError::Deserialize(inner) = manager(&dir).load().expect_err("damaged file") else {
        panic!("expected Deserialize")
    };
    let want = format!("settings serialize error: {inner}");
    let e = NativeStoreError(ConfigError::Serialize(inner));
    assert_eq!(e.to_string(), want);
    assert!(e.source().is_some(), "Serialize has an inner error");
}

#[test]
fn a_file_name_with_a_path_in_it_says_what_the_library_says_and_has_no_source() {
    let err = ConfigManager::<PersistedSettings>::new()
        .try_with_filename("../settings.json")
        .map(|_| ())
        .expect_err("a path in the file name is refused");
    assert!(
        matches!(err, ConfigError::InvalidPathComponent(_)),
        "got {err:?}"
    );
    let want = err.to_string();
    let e = NativeStoreError(err);
    assert_eq!(e.to_string(), want);
    assert!(
        e.to_string().contains("../settings.json"),
        "the text names the bad file name: {e}"
    );
    assert!(e.source().is_none(), "the variant holds only a String");
}

#[test]
fn a_platform_error_says_what_the_library_says_and_has_no_source() {
    let err = ConfigError::Platform("no config folder".to_string());
    let want = err.to_string();
    let e = NativeStoreError(err);
    assert_eq!(e.to_string(), want);
    assert!(
        e.to_string().contains("no config folder"),
        "the text carries the detail: {e}"
    );
    assert!(e.source().is_none(), "the variant holds only a String");
}

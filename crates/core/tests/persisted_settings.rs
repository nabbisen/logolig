//! Persisted-settings round-trip tests + `SettingsStore` trait behaviour (v1.4.0).
//!
//! Uses `InMemoryStore` as a fixture to test the trait without file I/O.
//! This also serves as a design test: any future `BrowserStore` must
//! satisfy the same trait contract.
//!
//! Test coverage:
//! - JSON serialise / deserialise round-trip (including missing-field tolerance)
//! - `load_or_default()` for first-run and existing-value cases
//! - `update()` read-modify-write correctness

#![allow(clippy::field_reassign_with_default)]

use std::cell::RefCell;
use std::convert::Infallible;

use logolig_core::{
    ExportPlan, InterfaceSize, PersistedSettings, ResizeAlgorithm, SettingsStore, ThemeMode,
};
use serde::{Serialize, de::DeserializeOwned};

// ---------------------------------------------------------------------------
// Test fixture: in-memory store
// ---------------------------------------------------------------------------

/// Simple store that holds a single `Option<String>` (JSON).
/// Uses `RefCell` for interior mutability. Not thread-safe (test use only).
struct InMemoryStore {
    blob: RefCell<Option<String>>,
}

impl InMemoryStore {
    fn empty() -> Self {
        Self {
            blob: RefCell::new(None),
        }
    }
}

impl<T> SettingsStore<T> for InMemoryStore
where
    T: Serialize + DeserializeOwned + Default,
{
    type Error = Infallible;

    fn load_or_default(&self) -> Result<T, Self::Error> {
        // Keep the borrow short to avoid conflicting with borrow_mut for the None case;
        // clone before matching — the standard RefCell pattern.
        let snapshot = self.blob.borrow().clone();
        match snapshot {
            Some(s) => Ok(serde_json::from_str(&s).expect("test JSON should parse")),
            None => {
                let d = T::default();
                let s = serde_json::to_string(&d).expect("default should serialize");
                *self.blob.borrow_mut() = Some(s);
                Ok(d)
            }
        }
    }

    fn save(&self, config: &T) -> Result<(), Self::Error> {
        let s = serde_json::to_string(config).expect("config should serialize");
        *self.blob.borrow_mut() = Some(s);
        Ok(())
    }

    fn update<F>(&self, f: F) -> Result<T, Self::Error>
    where
        F: FnOnce(&mut T),
    {
        let mut cfg = self.load_or_default()?;
        f(&mut cfg);
        self.save(&cfg)?;
        Ok(cfg)
    }
}

// ---------------------------------------------------------------------------
// 1. round-trip
// ---------------------------------------------------------------------------

#[test]
fn persisted_settings_round_trip_through_json() {
    let original = PersistedSettings {
        export_plan: {
            let mut p = ExportPlan::default();
            p.png_sizes = vec![32, 64, 192];
            p.algorithm = ResizeAlgorithm::Bilinear;
            p.include_svg = false;
            p
        },
        theme: ThemeMode::Dark,
        locale: Some("ja".to_string()),
        interface_size: InterfaceSize::Large,
    };

    let json = serde_json::to_string(&original).unwrap();
    let restored: PersistedSettings = serde_json::from_str(&json).unwrap();

    assert_eq!(restored.export_plan.png_sizes, vec![32, 64, 192]);
    assert_eq!(restored.export_plan.algorithm, ResizeAlgorithm::Bilinear);
    assert!(!restored.export_plan.include_svg);
    assert_eq!(restored.theme, ThemeMode::Dark);
    assert_eq!(restored.locale.as_deref(), Some("ja"));
    assert_eq!(restored.interface_size, InterfaceSize::Large);
}

// ---------------------------------------------------------------------------
// 2. load_or_default()
// ---------------------------------------------------------------------------

#[test]
fn load_or_default_returns_default_on_empty_store() {
    let store: InMemoryStore = InMemoryStore::empty();
    let loaded: PersistedSettings = store.load_or_default().unwrap();
    // Verify default ExportPlan values are returned
    assert_eq!(loaded.export_plan.png_sizes, vec![32, 192, 512]);
    assert_eq!(loaded.theme, ThemeMode::System);
    assert!(loaded.locale.is_none());

    // store now contains the default (written by load_or_default as a side effect).
    // A subsequent load returns the same value.
    let again: PersistedSettings = store.load_or_default().unwrap();
    assert_eq!(again.export_plan.png_sizes, loaded.export_plan.png_sizes);
}

// ---------------------------------------------------------------------------
// 3. update()
// ---------------------------------------------------------------------------

#[test]
fn update_modifies_and_persists() {
    let store: InMemoryStore = InMemoryStore::empty();
    // Call update assuming the default was written by the initial load_or_default.
    let _: PersistedSettings = store.load_or_default().unwrap();

    let after: PersistedSettings = store
        .update(|s: &mut PersistedSettings| {
            s.theme = ThemeMode::Light;
            s.export_plan.include_apple_touch = false;
        })
        .unwrap();
    assert_eq!(after.theme, ThemeMode::Light);
    assert!(!after.export_plan.include_apple_touch);

    // Immediately after, load_or_default returns the updated value.
    let reloaded: PersistedSettings = store.load_or_default().unwrap();
    assert_eq!(reloaded.theme, ThemeMode::Light);
    assert!(!reloaded.export_plan.include_apple_touch);
}

// ---------------------------------------------------------------------------
// 4. Forward compatibility (serde(default))
// ---------------------------------------------------------------------------

#[test]
fn missing_fields_are_filled_from_default() {
    // Simulate an old v1.4.0-pre JSON where some export_plan sub-fields
    // are missing. E.g. before v1.2.0, include_svg / vectorize_on_raster
    // did not exist.
    let legacy_json = r#"{
        "export_plan": {
            "include_ico": true,
            "png_sizes": [32, 192, 512]
        },
        "theme": "Dark"
    }"#;

    let restored: PersistedSettings = serde_json::from_str(legacy_json).unwrap();
    // Missing fields are filled with their defaults
    assert!(restored.export_plan.include_svg); // default = true
    assert!(restored.export_plan.vectorize_on_raster);
    assert!(!restored.export_plan.include_microsoft_app_logos); // v1.26.0 default = false
    assert_eq!(restored.theme, ThemeMode::Dark);
    assert!(restored.locale.is_none()); // missing → None
}

#[test]
fn entirely_empty_json_object_yields_full_default() {
    let restored: PersistedSettings = serde_json::from_str("{}").unwrap();
    let default = PersistedSettings::default();
    assert_eq!(
        restored.export_plan.png_sizes,
        default.export_plan.png_sizes
    );
    assert_eq!(restored.theme, default.theme);
    assert_eq!(restored.locale, default.locale);
}

// ---------------------------------------------------------------------------
// RFC 017: `ExportPlan::overrides` is retired (kept for compatibility, never written)
// ---------------------------------------------------------------------------

/// Parse JSON text into a generic value (to inspect keys without touching the retired field).
fn json_value(text: &str) -> serde_json::Value {
    serde_json::from_str(text).expect("valid JSON")
}

#[test]
fn an_old_settings_file_with_overrides_still_loads_with_every_other_value_intact() {
    let text = r#"{
        "export_plan": {
            "png_sizes": [64, 128],
            "include_ico": false,
            "overrides": [{"size": 32, "source_path": "x.png"}]
        },
        "theme": "Dark",
        "locale": "ja"
    }"#;
    let settings: PersistedSettings = serde_json::from_str(text).expect("an old file must load");
    assert_eq!(settings.export_plan.png_sizes, vec![64, 128]);
    assert!(!settings.export_plan.include_ico);
    assert_eq!(settings.theme, ThemeMode::Dark);
    assert_eq!(settings.locale.as_deref(), Some("ja"));
    // Values the file did not mention come from the default.
    assert!(settings.export_plan.include_apple_touch);
}

#[test]
fn default_settings_are_written_without_an_overrides_key() {
    let text = serde_json::to_string(&PersistedSettings::default()).expect("serialize");
    let plan = &json_value(&text)["export_plan"];
    assert!(
        plan.get("overrides").is_none(),
        "the retired field must not be written: {plan}"
    );
    // Sanity: the plan is there and carries its other keys.
    assert!(plan.get("png_sizes").is_some());
}

#[test]
fn an_old_file_is_saved_again_without_its_overrides_entry() {
    let text = r#"{"export_plan": {"png_sizes": [48], "overrides": [{"size": 32, "source_path": "x.png"}]}, "theme": "Light"}"#;
    let loaded: PersistedSettings = serde_json::from_str(text).expect("load");
    let saved = serde_json::to_string(&loaded).expect("save");
    let value = json_value(&saved);
    assert!(
        value["export_plan"].get("overrides").is_none(),
        "saved again: {saved}"
    );
    assert_eq!(value["export_plan"]["png_sizes"], serde_json::json!([48]));
    assert_eq!(value["theme"], "Light");
}

// ---------------------------------------------------------------------------
// RFC 021 (J10): one control for the SVG conversion setting, `vtracer_preset`
// ---------------------------------------------------------------------------

/// The slider and the nested pick list were two controls for this one field; now one group of
/// three names edits it. The stored values do not change: each name loads from an old file and
/// is written back as it was, and a file without the key gets the default.
#[test]
fn the_vtracer_preset_of_an_old_file_loads_and_round_trips() {
    use logolig_core::VtracerPreset;
    for (name, preset) in [
        ("Sharp", VtracerPreset::Sharp),
        ("Default", VtracerPreset::Default),
        ("PhotoRich", VtracerPreset::PhotoRich),
    ] {
        let text =
            format!(r#"{{"export_plan": {{"vtracer_preset": "{name}"}}, "theme": "Light"}}"#);
        let loaded: PersistedSettings = serde_json::from_str(&text).expect("an old file loads");
        assert_eq!(loaded.export_plan.vtracer_preset, preset, "{name}");

        let written = serde_json::to_string(&loaded).expect("serialize");
        assert_eq!(
            json_value(&written)["export_plan"]["vtracer_preset"],
            name,
            "{name} is written back as it was"
        );
        let again: PersistedSettings = serde_json::from_str(&written).expect("reload");
        assert_eq!(
            again.export_plan.vtracer_preset, preset,
            "{name} survives a second round"
        );
    }

    let without: PersistedSettings =
        serde_json::from_str(r#"{"export_plan": {"png_sizes": [32]}, "theme": "Light"}"#)
            .expect("load");
    assert_eq!(without.export_plan.vtracer_preset, VtracerPreset::Default);
}

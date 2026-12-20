//! # logolig-core
//!
//! Pure logic layer for the local-first favicon generator.
//!
//! This crate has **no dependency on iced or snora**.
//! That is not a convention — it is a hard constraint enforced by the
//! dependency graph. This gives us:
//! - Image-processing logic that can be unit-tested without a GUI
//! - A reusable base for a future CLI binary or WASM front-end
//! - No rebuild of this crate during GUI iteration cycles
//!
//! (§3.1, §16)
//!
//! # Drawing an SVG you did not write
//!
//! Drawing an SVG you did not write can take unbounded time and memory (a few hundred bytes can
//! ask for gigabytes), and this library does not bound it. If you accept such files, draw them in
//! a process you can stop, with a time and a memory limit. the program (`logolig`) does so. This concerns
//! `services::ingest` (its SVG path), `services::svg::analyze`, `services::preview::build_preview`
//! and `services::exporter::run_in_memory`.

pub mod domain;
pub mod error;
pub mod message_key;
pub mod services;
pub mod settings;

// Re-export the most commonly used types at the crate root so that
// upstream crates (the `logolig` program) can write `use logolig_core::SourceAsset`
// instead of the full module path.
pub use domain::{
    ExportPlan, FormatNote, ICO_SIZE_MAX, ICO_SIZE_MIN, Ingested, InterfaceSize,
    MICROSOFT_APP_LOGOS, MicrosoftAppLogoSpec, PNG_SIZE_MAX, PNG_SIZE_MIN, PersistedSettings,
    PreviewContext, PreviewProfile, ResizeAlgorithm, Rgba8, SourceAsset, SourceKind, ThemeMode,
    VtracerPreset, WebManifestSettings,
};
// Re-exported although deprecated: removing a public item would break the published API.
#[allow(deprecated)]
pub use domain::SizeOverride;
pub use error::AppError;
pub use message_key::MessageKey;
pub use services::exporter::{ExportReport, InMemoryArtifact};
pub use services::preview::PreviewCache;
pub use services::svg::SvgReport;
pub use services::transparency_audit::TransparencyReport;
pub use settings::SettingsStore;

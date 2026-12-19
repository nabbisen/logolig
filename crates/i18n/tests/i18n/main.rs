//! Integration tests for `logolig-i18n` (v1.5.0).
//!
//! Coverage:
//! - Bundled English dictionary parses without error (no missing keys)
//! - `Translator::t()` maps keys to the correct strings
//! - `Translator::t_args()` placeholder substitution works
//! - `Translator::translate_error()` is consistent with `AppError::args()`
//! - `Locale::from_bcp47` behaviour
//!
//! One integration test binary, `i18n`; its topics are the modules below (RFC 039).

mod advisories;
mod basics;
mod dialogs;
mod japanese;
mod limits_and_manifest;
mod offline_wording;
mod shortcuts;
mod worker;

//! `update` tests: conversion job identity and the one-file-chooser rule (RFC 011), and the dialog
//! rules that grew from it (RFC 031), in four parts: `stale_results`, `chooser`, `dialogs`, `notices`.
//!
//! The results of the asynchronous work carry the id of the job that started them; only the
//! newest job may change state or raise a toast. Messages are built by hand, so no task runs.

mod chooser;
mod dialogs;
mod notices;
mod stale_results;

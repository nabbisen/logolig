# Architecture

## Goals

The architecture exists to enforce four properties from the spec:

1. **Local-first.** No image data leaves the user's machine.
2. **Image quality.** Resize methods are pluggable; the default favors
   quality over speed.
3. **ABDD.** Accessibility is a typed concern, not a CSS afterthought.
4. **Maintainable code.** Domain logic is testable without a GUI runtime.

## Workspace layout

```
logolig/
├── Cargo.toml                       # [workspace] manifest (members: crates/app, crates/core, crates/i18n)
├── README.md, ROADMAP.md, LICENSE
├── docs/                            # src/ (this book: architecture, functional-spec, export-spec, ui-a11y,
│                                    #   user-guide, development), assets/ (screenshot), release-notes/
├── packaging/                       # linux/, windows/, icons/ (see packaging/README.md)
├── rfcs/                            # RFCs by lifecycle folder, handoffs/ (see rfcs/README.md)
├── scripts/                         # gui-session.sh, gui-verify*.{sh,py} (real-window runs),
│                                    # check-rfcs*.sh, appx-version*.sh, crate-names*.sh, make-test-font.sh
└── crates/
    ├── core/                        # package `logolig-core`: pure logic, no GUI deps
    │   ├── src/
    │   │   ├── lib.rs
    │   │   ├── error.rs             # AppError (Clone + Send), keyed via key()/args() since v1.5
    │   │   ├── message_key.rs       # MessageKey enum, the i18n vocabulary (v1.5+)
    │   │   ├── settings.rs          # SettingsStore<T> trait (v1.4+)
    │   │   ├── domain.rs / domain/  # export_plan, persisted_settings, source_asset, raster,
    │   │   │                        # preview_profile, resize_algorithm, vtracer_preset, theme_mode,
    │   │   │                        # web_manifest, microsoft_app_logo
    │   │   └── services.rs / services/
    │   │       ├── ingest.rs        # async file load (PNG/SVG/WebP/JPEG, magic-byte detection)
    │   │       ├── decode_png.rs, decode_webp.rs, decode_jpeg.rs   # → Rgba8
    │   │       ├── rasterize_svg.rs # SVG → Rgba8 (resvg + tiny-skia, per-size render)
    │   │       ├── svg.rs           # SVG analysis and the data-URL-only resource resolver
    │   │       ├── resize.rs        # Rgba8 → Rgba8 (fast_image_resize, Lanczos3 default)
    │   │       ├── canvas.rs        # contain-fit onto a square canvas (non-square sources)
    │   │       ├── flatten.rs       # composite on white (keep-transparency off)
    │   │       ├── vectorize.rs     # Rgba8 → SVG string (vtracer)
    │   │       ├── transparency_audit.rs, monochrome.rs, preview.rs
    │   │       ├── manifest_writer.rs, html_snippet.rs
    │   │       ├── encode_png.rs, ico_writer.rs
    │   │       └── exporter.rs      # in-memory export (primary) and the disk export (library API)
    │   └── tests/                   # one integration-test crate per theme (see crates/core/Cargo.toml)
    ├── i18n/                        # package `logolig-i18n`: translations (v1.5+)
    │   ├── src/
    │   │   ├── lib.rs               # Translator + Locale public API
    │   │   ├── locale.rs            # Locale enum, sys-locale OS detection
    │   │   ├── dictionary.rs        # bundled TOML → typed struct, exhaustive lookup
    │   │   └── translator.rs        # Translator { t(key), t_args(key, args), translate_error }
    │   ├── locales/                 # en.toml (v1.5), ja.toml (v1.6)
    │   └── tests/
    └── app/                         # package and binary `logolig`: iced + snora GUI
        └── src/
            ├── main.rs              # thin entry point
            ├── app.rs               # run / theme / subscription / view (wiring only)
            ├── app/                 # state.rs, message.rs, update.rs + update/*.rs (input, convert,
            │                        # download, nav, settings, manifest), toast.rs, persist.rs,
            │                        # (the update tests are in app/tests.rs + app/tests/)
            ├── shell.rs             # snora::AppLayout assembly
            ├── focus.rs             # Tab routing and keeping the focused control in view
            ├── shortcuts.rs         # the global keyboard shortcuts (one owner)
            ├── portal.rs            # probe for a missing file dialog (session bus)
            ├── native_store.rs      # SettingsStore impl for the native target (v1.4+)
            ├── task_queue.rs        # iced::Task helpers (blocking pool, ZIP)
            ├── toast_time.rs        # toast lifetime from the text length
            ├── worker.rs / worker/  # SVG work in a worker process that can be stopped (RFC 046): wire
            │                        # (framed format), request, answer, plan_codec, error_codec, serve (the
            │                        # worker), run (the program's side), limits, setup (program and limits)
            ├── window.rs            # window settings (the application id; the rest are iced defaults)
            ├── result.rs            # in-memory ResultAssets bundle (since v1.16)
            ├── ui.rs / ui/
            │   ├── drop_zone.rs, converting.rs, result_view.rs      # the Home flow
            │   ├── customize_page.rs + advanced_drawer.rs + advanced_drawer/   # Customize
            │   ├── settings_page.rs, preview_panel.rs + preview_panel/
            │   ├── sidebar.rs       # side navigation (desktop) and bottom bar (mobile)
            │   ├── choice.rs        # radio groups and checkboxes on snora's controls (1.28)
            │   ├── cues.rs          # busy and success marks from the icon font (1.28)
            │   ├── command_keys.rs  # a command chord carries no text (1.28)
            │   └── colors.rs        # theme-aware colour helpers (since v1.14)
            └── tests.rs + tests/    # the crate-wide suites: text_guard/ (source guards), ui_layout/ (the
                                     # headless UI test level, 1.28), layout.rs (where tests may live);
                                     # a module's own unit tests are its tests.rs + tests/<topic>.rs
```

The split is **enforced by the dependency graph**: `logolig-core`
declares no dependency on iced, snora, or `logolig-i18n`, so importing
them from inside `logolig-core` is a compile-time error.
`logolig-i18n` depends on `logolig-core` one-way (it speaks the
core's `MessageKey` vocabulary). The program `logolig` consumes both.
Architectural drift is caught by `cargo check`, not by code review.

The original spec (§9) suggested a single-crate layout with a `domain/
mod.rs` style. Two adjustments were made and signed off on:

- **No `mod.rs`** — Rust 2018+ style is mandated by the spec itself
  (§2.1), so each module is `foo.rs` next to a `foo/` directory.
- **Workspace** — preferred over a single crate because it makes the
  domain/services/UI separation a structural fact rather than a
  convention. snora itself uses the same split (`snora-core` /
  `snora`), so the pattern is idiomatic.

## State model

A single `AppState` lives in the program (`crates/app`). Pure functional `view` and
`update` operate on it:

```text
                ┌─────────────┐
                │   AppState  │
                └──────┬──────┘
                       │
        view(state)    │    update(state, message)
       (pure)          │   (state mutation)
                       │
                ┌──────▼──────┐
                │  iced::run  │
                └─────────────┘
```

`AppState` (`crates/app/src/app/state.rs`) holds:

| Field | Purpose |
| --- | --- |
| `screen: Screen` | Current Home-flow screen (Empty / Converting / Result) |
| `nav_page: NavPage` | Current side-nav page (Home / Customize / Settings) |
| `theme: ThemeMode`, `translator`, `locale_override` | Theme (System / Light / Dark); active translator; the language the user picked (`None` follows the OS) |
| `source_path` / `source_asset` | The loaded image (immutable; non-destructive) |
| `preview`, `preview_cache` | Current preview context + background; the resized rasters it draws |
| `transparency: Option<TransparencyReport>` | Alpha classification of the loaded image (prevents duplicate advisories) |
| `result_assets: Option<ResultAssets>` | In-memory generated artifacts shown on the Result screen |
| `result_preview_open: bool`, `advanced_extras_open: bool` | Whether the Result preview panel / Customize's infrequently changed section is expanded (session only) |
| `export_plan: ExportPlan`, `png_size_input` | What and how to generate; the text typed into the custom-size field |
| `store: Option<NativeStore>` | Settings persistence (`None`: persistence disabled, the app still works) |
| `job_id: u64` | Id of the newest job (incremented only when a file starts loading); an asynchronous result that carries another id is stale and dropped |
| `dialog_open: bool` | A file dialog (the chooser or a Save dialog) is open and has not answered; a further request does nothing until it answers |
| `toasts`, `next_toast_id` | Notifications; id source. The toast stack of `snora` keeps each toast's countdown and sends `DismissToast` when it ends (or when its close button is used) |
| `window_size`, `file_drag_hovering` | Window size in logical pixels (the mobile breakpoint is 768 px); an OS file drag is over the window |

### Screen states

There are **three** Home-flow screens. `Failed` is deliberately omitted:
errors become `Toast::persistent()` notifications instead of taking over
the screen. A persistent error toast is dismissible from any screen and
keeps the user's context intact.

```text
   Empty ──drop / pick──> Converting ──conversion ok──> Result
     ▲                         │                         │
     └──────────── Back ───────┴──────────── Back ───────┘
```

On any error, the state machine returns to `Result` when previous
in-memory assets are still available; otherwise it returns to `Empty`.
A persistent error toast is enqueued.

## Message flow

```
[user gesture]                   [task completion]
      │                                 │
      ▼                                 ▼
   Message::FileDropped            Message::IngestCompleted(Result<...>)
      │                                 │
      ▼                                 ▼
   start_ingest(path)               Ok → preview task + convert task
      │                             Err → fail() → toast
      ▼
   iced::Task::perform(
     logolig_core::services::
       ingest::ingest(path),
     Message::IngestCompleted)
```

When conversion completes, `Message::ConvertCompleted` stores
`ResultAssets` in memory and switches to `Screen::Result`. Individual
download and ZIP download messages write bytes only after the user picks
a save target.

Heavy work is run via `iced::Task::perform`, never on the UI thread.
The Task helpers live in `crates/app/src/task_queue.rs` because they
depend on both `iced::Task` and `crate::app::Message`.

## SVG work in a worker process (RFC 046)

Parsing and drawing an SVG can take unbounded time and memory, and a thread cannot be stopped from
outside. `crates/app/src/worker/` therefore runs that work in **the program itself, started as a
worker** (`logolig --svg-worker`): one worker per request, one framed request on its standard input
and one framed answer on its standard output (the format is described at the top of
`worker/wire.rs`, every length bounded, nothing guessed). The program waits for it on a plain
thread and answers through a channel, holds it to a **time limit of 30 s** and, on Linux, a **memory
limit of 1 GiB** (`VmRSS` read from `/proc` every 5 ms), and kills it past either or when asked
(**Cancel** is a kill with no message). The worker takes the path and runs the library's own
`ingest_noted`, so the application never decides what an SVG is; it ends itself when its standard
input closes (so a program that is killed leaves no worker), and on Linux it raises its own
`oom_score_adj`. On Windows there is the time limit and Cancel but no memory limit (`std` cannot
read another process's memory). The libraries `logolig` and `logolig-i18n` are unchanged: the
isolation belongs to the application.

### The load path (job S2)

`start_ingest` starts **one request for the file's path** and the screen is `Converting` at once; the
request asks the worker to read the file and, **if it is an SVG**, to analyse it, build the two
previews and convert it (a raster file is only read there: its preview and conversion are the
program's own tasks, as before). The request is started when its task is polled, and
`AppState::load_stop` holds the way to stop it. One message, `LoadFinished`, brings the end of the
request, and its handler (`app/update/load.rs`) does **not** apply the parts itself: after the one
rule of RFC 011 (only the newest job may change anything; a stopped request says nothing) it gives
each part to the handler it always had, in this order: the file's state change (and its notices),
`SvgAnalyzed`, `PreviewBuilt`, `ConvertCompleted` (the result cards are made on the blocking pool
by `task_queue::collect_task`, so the thumbnails are not decoded on the thread that draws the window).
The rebuild of the previews of an SVG (a change of the resize algorithm, a reset of the plan) is one
request on the bytes the program holds (`PreviewRebuilt`, with `AppState::rebuild_stop`). The message
carries the path the request was made for, and the previews are stamped with it, so an answer that comes
after another file became the source is dropped by `preview_built`; a file that is applied
(`apply_ingested`, for both kinds) also stops a running rebuild.

**At most two workers run at a time**: a load and a rebuild. A newer file stops the older load and
a running rebuild (a kill; the job number also drops whatever answer was already on its way), a newer
rebuild stops the older one. **Cancel** (the button of the Converting screen, or Esc there, in every phase of it) stops the
load and puts back what a rejected file would put back (`ingest_return`), with no toast; where nothing
can be put back it lands where `fail` would, with no error text. A request that ended without the work
answering is told to the user by **kind**: "too complex" for a time limit, a memory limit and a death
while drawing, "could not be run" for a worker that could not be started or said something unreadable
(a fault of the program or the machine, not of the drawing); how it ended is not shown, and the
program has no log for it. The state holds the program and the limits it starts workers with
(`worker::Setup`), so a test of the state names a stand-in and small limits.

## Why snora

The spec mandates ABDD. `snora-core::LayoutDirection` (LTR/RTL)
together with `Edge::{Start, End}` express layout in **logical**
positions, so a single direction toggle mirrors the entire UI.
Toast lifecycle (transient vs. persistent), modal backdrop dismissal,
and bottom-sheet sizing are all expressed as enums rather than
boolean flags or magic numbers.

That alignment is why we chose snora over a hand-rolled iced shell.

## How v1 was built

Logolig v1 was assembled in four ordered increments. Each one closed
on a green `cargo check --workspace` and a passing `cargo test
-p logolig-core` before the next began. The progression is recorded
here both as build history and as a map for future contributors who
want to retrace the design decisions.

| Step | Deliverable | Released as |
| --- | --- | --- |
| 1 | Skeleton, state model, snora layout | v0.1.0 |
| 2 | Drop reception + image processing pipeline | v0.2.0 |
| 3 | Context preview UI + theme toggle + a11y polish | v0.3.0 |
| 4 | ICO writing, export, HTML snippet generation | v0.4.0 |
| — | Stabilization, freeze | **v1.0.0** |

After v1.0.0 stabilized, the v1 line continued with feature releases
that strengthen the core for v2 reuse:

| Version | Theme |
| --- | --- |
| v1.1.0 | WebP input (decoder, magic-byte detection, size parser) |
| v1.2.0 | SVG output (raw passthrough for SVG sources, vtracer for raster) |
| v1.3.0 | Advanced settings UX overhaul (chip-style size editors, per-artifact toggles, validation in core) |
| v1.4.0 | Persisted settings (`SettingsStore` trait in core; `NativeStore` wraps `app-json-settings` v2 ConfigManager; immediate-save on every user change; `PersistedSettings { export_plan, theme, locale }` with `serde(default)` for forward compat) |
| v1.4.1 | Internal improvements: vtracer presets (Sharp / Default / PhotoRich) for vector quality control; "Reset to defaults" button on advanced drawer; persistent success toast on export so the completion message stays visible until dismissed |
| **v1.4.2** | **Internal refinements**: Sharp preset re-tuned to a single-parameter delta from defaults (`corner_threshold: 60 → 80`) after user testing showed the v1.4.1 multi-parameter version did not improve quality and possibly worsened it; Export success toast switched from persistent back to a 7-second transient (long enough to read the path, short enough not to linger); Sharp preset now follows an empirical-tuning approach where future adjustments will be made one parameter at a time so their effect is observable |
| **v1.5.0** | **i18n base (English)**: new `logolig-i18n` crate with a typed `Translator` API; all UI strings keyed via `logolig::MessageKey` enum (compile-time exhaustiveness checking via the dictionary's `match` so translation files must satisfy the enum, or build fails); `AppError` keyed via `key()` and `args()` so error toasts translate automatically; `sys-locale` for OS locale detection with explicit override available in advanced settings ("Language" pick_list); English-only ship — Japanese arrives in v1.6.0 by adding `ja.toml` and a `Locale::Ja` variant |
| **v1.6.0** | **Japanese translation**: `Locale::Ja` variant added to `logolig-i18n`, full `ja.toml` dictionary covering all ~80 `MessageKey` variants, `from_bcp47` extended to recognise `ja` / `ja-JP` / `ja_JP` / `ja_JP.UTF-8` (POSIX locale form). The work was small because v1.5.0 had set up the structure: a new locale needed only an enum variant, a TOML file, one `include_str!` arm, and one `match` arm in `locale_message_key`. UI code, advanced drawer pick_list, error toasts, and persistence picked up Japanese automatically because everything routes through `MessageKey`. 7 new tests verify Japanese parses, differs from English on UI keys, and substitutes placeholders correctly. |
| **v1.7.0** | **Transparency checker**: a new `logolig (core)::services::transparency_audit` classifies the loaded image into `FullyOpaque` / `FullyTransparent` / `HasTransparency` by single-pass alpha scan with early termination. Audit fires once per ingested image during the first valid `PreviewBuilt`, and a Warning toast is shown for the two extreme cases — typical favicon failure modes (white-square-on-dark for fully opaque sources, empty-canvas for fully transparent ones) that users would otherwise only catch after exporting and seeing the result in their browser. The preview panel adds a "Show transparency checker" checkbox: when on, framing (browser-tab chrome, smartphone home) is replaced with a dedicated checker view — light/dark grey 12px tiles with the icon overlaid at native size — so transparent regions become visually unambiguous. The checker handle is computed once via `OnceLock`. Halo and pre-multiplied-alpha detection are deliberately out of scope: their thresholds risk false positives on legitimate anti-aliasing. The two binary-decision extreme cases (alpha all 255, alpha all 0) carry no such ambiguity. |
| **v1.8.0** | **Web manifest output**: new `domain::WebManifestSettings` (name / short_name / theme_color / background_color), new `services::manifest_writer` produces `manifest.webmanifest` JSON with `icons` derived from `ExportPlan.png_sizes` so manifest icons stay in sync with what's actually written. `start_url = "/"` and `display = "standalone"` are deliberately fixed (favicon users rarely change them, and exposing them widens the UI surface for little gain — v1.8.x can add them if needed). The HTML snippet emits `<link rel="manifest">` when active. `ExportPlan.web_manifest: Option<WebManifestSettings>` opt-in by default. `serde_json` graduated from dev-dep to runtime workspace dep. Color validation runs at export-time, not on every keystroke (avoids the `#FF` mid-typing warning UX). 14 manifest_writer tests + 3 html_snippet tests + the same exhaustive-MessageKey-translation pattern catches dictionary drift at compile time. |
| **v1.9.0** | **Monochrome output set**: `services::monochrome` produces a BT.709 grayscale `Rgba8` from any input (alpha preserved, sRGB-aligned coefficients). `ExportPlan.monochrome: bool` opt-in, default `false`. When enabled, exporter writes a `mono/` subdirectory containing grayscale versions of each PNG size and (if `include_ico` is also on) the ICO. apple-touch-icon, the HTML snippet, and `manifest.webmanifest` are deliberately not mono'd — apple-touch is color-first on iOS, the snippet/manifest aren't pixel data. SVG monochrome is not yet implemented (color replacement on arbitrary SVG sources — paint attrs, inline styles, gradients, external CSS — is a separate problem; v1.9.x will revisit by going raster→grayscale→re-vectorize). The `finalize` rename phase was rewritten to handle subdirectory paths via `strip_prefix(output_dir)`, and staging cleanup uses `remove_dir_all` to handle the (intentionally empty by then) `mono/` staging subdir. The `<link rel="manifest">`-style HTML auto-injection is intentionally absent for mono — `prefers-color-scheme` integration is too project-specific to template; the [export specification](./export-spec.md#using-the-monochrome-set-in-your-head-optional) shows the diff users can paste in. 9 monochrome unit tests + 3 exporter integration tests verify file structure and that mono PNG bytes differ from color PNG bytes. |
| **v1.10.0** | **Information design redesign — main panel + advanced drawer**: the main panel was reorganized so the preview is the visual main subject (centered, with surrounding controls trimmed). The two pickers are now labeled and parallel: "View as: Browser tab / Phone home / Checker" (the v1.7 standalone `preview_checker` toggle was promoted to a `PreviewContext::TransparencyChecker` variant, making the three options mutually exclusive at the type level), and "Surface: System / Light / Dark" which is automatically disabled when Checker is active because surface tinting has no effect on the checker view. Active picker buttons get a background fill and a text prefix so that state is not conveyed by colour alone (ABDD §12); the prefix actually drawn was `✓`, never the box prefix this row first named, and both were replaced in 1.28.0 by radio groups. The advanced drawer was regrouped into four explicit sections — **What to export** (file kinds + sizes), **Extras** (Web manifest, Monochrome — visually quieter), **Rendering quality** (resize algorithm), **App preferences** (language) — to match the user's mental order: what → how it's drawn → app-wide. Within "What to export" the SVG checkbox now nests vectorize-on-raster and the vtracer preset under itself with a 20px indent, making the parent/child relationship visible. PNG and ICO size sets get a quiet "at defaults: 32 / 192 / 512" badge when they match `ExportPlan::default_png_sizes()` / `default_ico_sizes()`; typing into an adjacent input switches them to the full chip editor. `Message::PreviewCheckerToggled` was removed since the context picker now covers it. |
| **v1.10.1** | **Crash fix**: `cosmic-text` 0.15 panicked on `text(...).size(0)` (line height cannot be 0). v1.10.0 introduced this with a "hidden a11y label" next to the Export button, but iced 0.14 has no a11y wiring so it was non-functional anyway. Removed; a11y label constants stayed defined for the future (they were never used and were removed in 1.28.0). |
| **v1.10.2** | **Main panel refresh**: the top of the window is now a single header bar — left side shows the app name "Logolig" muted with a "— favicon generator" tagline; right side is a row of four icon-only buttons (language-cycle glyph for language cycle, `◐`/`☀`/`☾` for theme cycle, `⚙` for advanced, `✕` for close) each wrapped in an iced 0.14 `tooltip`. The footer was dropped because the advanced toggle moved into the header. Icon buttons are transparent until hovered; the close button is separated from the others by a wider 16px gap to reduce mis-clicks. The drop zone was slimmed to a single headline ("Drop PNG, SVG, or WebP") plus the Choose file… button, wrapped in a soft-bordered card with rounded corners and a weak fill — iced 0.14 has no `border-style: dashed`, so the card uses a 2px solid border + tinted background instead. The language picker was removed from the advanced drawer (now reachable only via the header icon, which cycles System default → English → Japanese in three clicks); the `language_row` UI helper, `LocalizedLocaleChoice` wrapper, and `App preferences` advanced group are all gone. App close is wired through `iced::window::latest().and_then(window::close)` because iced 0.14 doesn't expose the active window id directly. |
| **v1.10.3** | **Advanced drawer accordion**: each of the three groups ("What to export", "Extras", "Rendering quality") now has a clickable heading that toggles its body. Default state opens "What to export" only — Extras and Rendering quality start collapsed because most users never touch them. The chevron glyph reflects state (`▼` expanded, `▶` collapsed) so it conveys two ways: shape silhouette and direction. State lives in the new `AdvancedGroupExpansion` struct on `AppState`, with no persistence — every time the drawer is opened it resets to the default expansion, on the assumption that the user is starting a fresh task and the most relevant group should always be the first one they see. The `Message::AdvancedGroupToggled(AdvancedGroup)` handler is a one-line `state.advanced_groups.toggle(group)`. The previous `group_heading` helper was replaced by `accordion_group(label, expanded, on_toggle, body)` which renders the clickable header button and conditionally the body. |
| **v1.11.0** | **JPEG support**: new `SourceKind::Jpeg` (extension `.jpg`/`.jpeg`), magic-byte detection (`FF D8 FF` SOI), `services/decode_jpeg.rs` going through `image::load_from_memory` (which fills the missing alpha channel with 255). Width/height are parsed from the first SOF (Start Of Frame) marker — `parse_jpeg_size` walks the JPEG marker segments, skipping standalone markers (SOI/EOI/RSTn/TEM) and segments with length fields, until it finds a SOF (markers C0–C3, C5–C7, C9–CB, CD–CF), then reads height (BE, 2 bytes) and width (BE, 2 bytes) from the data area. Image crate `jpeg` feature added to workspace. Pipeline branches updated: `preview::render_at`, `exporter::run` (decoded_raster + SVG vectorize), `exporter::render_at_size`. Drop-zone i18n updated to "Drop PNG, SVG, WebP, or JPEG". Educational warning: since JPEG cannot store an alpha channel, the v1.7 transparency audit always returns `FullyOpaque` for JPEG inputs; rather than show the generic "no transparency detected" warning (which sounds like the user did something wrong), the `PreviewBuilt` handler branches on `SourceKind::Jpeg` and surfaces a JPEG-specific toast — `ToastJpegInputTitle` / `ToastJpegInputBody` — explaining that JPEG cannot have transparency and recommending PNG with a cut-out background. Tests: 5 decode_jpeg + 4 ingest cases (magic byte, both extensions, SOF parsing, truncated-file robustness). |
| **v1.12.0** | **Edit-screen flow + preview redesign**: the preview screen now has the back-navigation paths users were missing. A "← Back" button (`Message::EditCancelled`) clears the loaded source and returns to the empty drop-zone screen, and a "↻ Re-select" button reuses `Message::PickFileRequested` to open the file picker without leaving the screen — if the user cancels the picker, they stay on the current edit screen. Both auxiliary buttons sit on the left of the action row with a controlled muted style (transparent background, weak border, hover tint) to differentiate them from the primary Export button on the right (theme-primary, larger padding, heavier text). The header was made screen-aware: on the empty/importing/exporting screens it shows "Logolig — favicon generator" as before, but on the preview/export-ready screens it shows the loaded file's display name in a slightly darker color (`FILE_NAME_COLOR`), making the loaded image the screen's subject. The preview screen got a centered page title ("Preview & Generate Favicon") above a soft-bordered preview card. Inside the card, the View as / Surface picker rows are centered and sit *above* the preview frame, so they read as "controls for this preview". The preview frame itself uses `Length::FillPortion(4)` for its height with `max_width(560.0)` / `max_height(560.0)` caps and `Length::Fill` width — the size now scales with window height (≈4/7 of the available vertical space) instead of being pinned to whatever the inner content (tab mock, phone mock, checker) wanted, which fixes the "Export button jumps when switching modes" issue. ESC-to-back was deferred to a future release because it requires an `iced::keyboard::on_key_press` subscription that doesn't yet exist in the app. A separate request document, `docs/src/snora-upstream-request-bottom-sheet.md`, was prepared for the snora maintainer covering the BottomSheet scrolling and sticky-footer needs that will unblock v1.14.0. |
| **v1.13.0** | **snora 0.4 → 0.8 migration**: snora 0.8.0 ships an API restructure that resolves several pending logolig blockers in one upgrade. The framework was split into a 3-crate workspace (`snora-core` for vocabulary, `snora-widgets` for prefab visuals, `snora` as the engine umbrella); the bottom-only `BottomSheet` was generalized into `Sheet` + `SheetEdge` (Top/Bottom/Start/End) + `SheetSize` (axis-perpendicular size; `OneThird` / `Half` / `TwoThirds` / `Ratio(f32)` / `Pixels(f32)`); `AppLayout::bottom_sheet` was renamed to `AppLayout::sheet`; `lucide-icons` and `svg-icons` features are now usable; new `Tab` / `TabBar` / `Crumb` / `BreadcrumbAction` vocabulary was added (logolig is single-screen so doesn't consume them yet); the toast position default flipped from `BottomEnd` to `TopEnd`, which was exactly what logolig wanted in the never-shipped v1.16.0 plan — that whole roadmap line is now redundant and was removed. logolig's migration is small and surgical: `snora = { version = "0.8", default-features = false }` in workspace `Cargo.toml`; `BottomSheet` → `Sheet`, `SheetHeight` → `SheetSize`, `with_height(...)` → `with_size(...)`, `bottom_sheet(...)` → `sheet(...)` in `shell.rs`. `Sheet::new`'s default edge is `SheetEdge::Bottom`, so the visual behavior is identical to the previous `BottomSheet`. `lucide-icons` adoption (replacing the existing Unicode-glyph icon buttons in the header) is intentionally **out of scope for this version** — that's an independent UX decision, scheduled for a later v1.13.x or v1.14.x phase, so this release stays purely a dependency/API update. The same Sheet upgrade also clears the path for the v1.15.0 advanced-drawer scrolling work: with the new `Sheet` being a pure content carrier, wrapping the drawer body in `iced::widget::scrollable` becomes the obvious solution and no longer requires upstream coordination — the `docs/src/snora-upstream-request-bottom-sheet.md` request document is now historical context only. |
| **v1.14.0** | **Dark-mode colour integrity + visual hierarchy**: ~10 hardcoded `Color::from_rgb(...)` constants (all assuming the light theme) replaced with role-based colours via `iced::extended_palette()`. New module `crates/logolig-app/src/ui/colors.rs` provides role functions (`app_name(theme)` / `tagline(theme)` / `file_name(theme)` / `page_title(theme)` / `section_label(theme)` / `group_heading(theme)` / `muted_text(theme)` / `drop_zone_headline(theme)` / `badge_muted_bg(theme)`); each screen receives a resolved `&Theme` via `crate::app::resolve_theme(state)`. The boundary between "theme-reactive" and "intentionally hardcoded" is documented: hardcoded items are (a) checkerboard greys (`#E6E6E6` / `#C0C0C0` — indicators of transparency itself) and (b) browser-tab / phone / wallpaper preview colours (controlled by the Surface picker, an independent axis). Unified role names across screens make font-size ↔ role ↔ theme-reactivity relationships explicit. `accordion_group` extended with `heading_color: Color`; `subsection` extended with `muted_color: Color`; `size_subsection` calls `resolve_theme(state)` for the "at defaults" badge colour. Light/dark switching via the `◐/☀/☾` header button; all text, card borders, badge backgrounds, and muted descriptions follow the theme. |
| **v1.15.0** | **Advanced drawer scroll + sticky footer**: the old layout placed Reset/Close at the end of a single column, so fully expanding all accordions pushed the footer off the bottom of the sheet. Fix: drawer split into three rows — (1) title area (`Length::Shrink`, pinned top), (2) `iced::widget::scrollable`-wrapped group content (`Length::FillPortion(1)`, fills remaining space), (3) footer (`Length::Shrink`, pinned bottom = sticky). Only the middle row scrolls; title and footer are always visible. Because snora 0.8's `Sheet` is documented as a pure content carrier, the wrapping is done entirely on the logolig side. Reset (left, destructive-leaning — transparent bg + `palette.danger.weak.color` border, hover tints with danger at alpha 0.15) and Close (right, neutral — `secondary_button_style`) are visually differentiated by position + border colour + hover feedback; `Space::new()` in the row creates the left-right separation. Always-visible scrollbar (iced 0.14 default) signals "more content below". Sheet size remains `SheetSize::Half`. |
| **v1.16.0** | **Screen structure revision — first stage of the new external design**: screen states simplified from 5 (`Empty / Importing / Preview / Exporting / ExportReady`) to 3 (`Empty / Converting / Result`). The Preview state is removed; the v1.15 flow "confirm via View-as pickers → press Export to write" becomes "drop file → auto-convert → Result screen with asset cards + individual DL / ZIP DL". Preview inspection is preserved as an optional collapsible section ("▶ Preview") on the Result screen. In-memory conversion: conversion results are held in `crate::result::ResultAssets` (app state) and written to disk only when the user presses a download button, decoupling generation from saving. ZIP bundle uses the `zip = "2"` crate. Two new UI modules: `ui::converting` (replaces the old Importing/Exporting screens) and `ui::result_view` (3-column asset card grid; `ResultAssetKind` drives card appearance — raster thumbnail for PNG/ICO, `<>` placeholder for SVG, etc.). Each card shows file name, thumbnail, badge (PNG/ICO/SVG/HTML/JSON), dimensions (images only), human-readable size, and a per-card download button. "Download all (ZIP)" button at the bottom. Total artifact bytes are typically < 1 MB, so in-memory holding cost is negligible. BMP input deferred (separate phase). |
| **v1.17.0** | **Settings drawer → Right Sheet + flat layout**: migrated from Bottom Sheet to Right Sheet (`SheetEdge::End`); content reorganised into a flat section structure matching the design mock. Settings not in the mock (apple-touch-icon / HTML snippet / web manifest / monochrome / resize algorithm / vectorize_on_raster) are collected under a collapsible "Advanced" chevron (accessible to power users without cluttering the main view). ICO generation section removed entirely — favicon.ico is always produced at fixed sizes (16/32/48), requiring no user input. PNG output sizes: six preset checkboxes (16/32/48/96/192/512) plus a custom-size input. SVG conversion: 3-position discrete slider (Simple ↔ Detailed) mapping to vtracer presets Sharp / Default / PhotoRich. Right Sheet width: `window_width / 3.0` clamped to `[280 px, 480 px]` (`shell::drawer_pixel_width`); calculated on the app side because snora 0.8 `SheetSize` has no min/max combination mechanism. Window size subscribed via `iced::window::events()` `Resized` / `Opened` → `Message::WindowResized`. Footer: only "↻ Reset" (left-aligned); Close consolidated into the × button. Old accordion helpers, `AdvancedGroup*` types, `badge_muted_bg`, and `close_button_style` removed. 9 new `MessageKey` entries + en/ja translations. Keep-transparency toggle: UI only in v1.17 (always true placeholder); full implementation in v1.21.0. |
| **v1.18.0** | **Header icons moved to a left vertical sidebar**: old top-right horizontal icon row (language / theme / settings / close) migrated to a left sidebar per the design mock. Header simplified to app name (Empty/Converting) or file name (Result) only. Close button removed entirely — delegated to the OS native window chrome (future browser-port consideration). Icons: lucide-icons via snora 0.8 `widgets` + `lucide-icons` features — `lucide::Settings` / `lucide::Languages` / `lucide::Moon`. Old cycle-UI `language_icon_glyph()` / `theme_icon_glyph()` removed. Language/theme pickers implemented as click-to-open popups via snora's `context_menu` slot (`AppLayout::context_menu(...)` + `on_close_menus`; outside-click dismisses); only one open at a time. Cycle UI replaced by direct selection (`LocalePicked(Option<Locale>)` / `ThemePicked(ThemeMode)`) with ✓ prefix on the current value. Sidebar: 90 px wide, icon (22 px) + label (11 px) two-row layout assembled on the logolig side (snora's `app_side_bar` widget is 64 px + tooltip only, not matching the mock's label-below style). Active state: `palette.background.strong.color` at alpha 0.35 + label colour switches to `page_title` (ABDD §12, not colour alone). `AppLayout::side_bar(...)` slot integrates with snora's skeleton and supports automatic LTR/RTL layout. 9 new `MessageKey` entries + en/ja translations. Simplified Chinese locale deferred to a separate phase. |
| **v1.19.0** (no tag; its changes are in the 1.20.0 tag) | **Dead Message cleanup + `exporter::run_in_memory` direct API**: 6 dead `Message` variants removed — `ExportRequested` / `ExportDirPicked` / `ExportCompleted` (old "Export → pick dir → bulk write" flow, superseded by per-file DL / ZIP DL in v1.16), `LocaleCycled` / `ThemeToggled` (old cycle UI, superseded by direct pickers in v1.18), `AppCloseRequested` (old close button, removed in v1.18). Related handlers, `pick_export_dir_task`, `export_task`, old `action_row` in `preview_panel`, and orphaned `secondary_button_style` all removed. Core change: **`exporter::run_in_memory(asset, plan) -> Result<Vec<InMemoryArtifact>, AppError>`** added — pure in-memory, zero disk I/O, future browser-port friendly, no temp-directory leak risk. Old `exporter::run` (disk version) refactored into a thin wrapper that calls `run_in_memory` then writes atomically via a staging directory; existing 12 tests pass unchanged. `task_queue::convert_in_memory_task` renamed to `convert_task` and simplified to call `run_in_memory` directly (temp-directory create/write/read/cleanup cycle eliminated). 5 new unit tests for the in-memory API covering artifact count / order / relative paths / byte-level match with disk run / mono subdirectory representation / error cases / optional artifact toggles. |
| **v1.20.0** | **Mobile layout**: window width `< 768 px` (Bootstrap `md` breakpoint / old iPad mini portrait boundary) is treated as mobile. Detection centralised in `app::is_mobile(state) -> bool`; each UI module branches on it. Changes: (1) Left sidebar (90 px) → bottom nav (64 px tall, 3 equal cells) on mobile. New module `ui::bottom_nav` (twin of `ui::sidebar`) fires the same Messages and uses the same active-state style. `shell.rs` switches between `AppLayout::side_bar()` (desktop) and `AppLayout::footer()` (mobile). (2) Settings Right Sheet width on mobile: clamped to `[280, window_width - 16]` (nearly full-width, 16 px margin). Desktop retains v1.17 `[280, 480]`. `drawer_pixel_width(window_width, mobile)` signature updated. (3) Asset card grid: 2 columns mobile, 3 desktop. `result_view::build_grid` gains `columns: usize`. (4) Header horizontal padding: 20→8 on mobile; vertical unchanged. Startup transient: `AppState::window_size` defaults to 1280×720 so the first frame may render as desktop before the first resize event corrects it — harmless. |
| **v1.21.0** | **Keep-transparency toggle (full implementation)**: the "Keep transparency (alpha)" checkbox added in v1.17.0 as a UI-only placeholder (always true) is now a real setting. New `ExportPlan::keep_transparency: bool` field (default `true` — modern favicon standard, backward-compatible). Old settings JSON without this field is filled via struct-level `#[serde(default)]`. When false: every pixel is composited against a white background using Porter-Duff "over", producing a fully-opaque `Rgba8`. New module `services::flatten` implements `flatten_to_white(rgba) -> Rgba8` with 5 unit tests. Applied at the final stage of `exporter::render_at_size`, covering all raster outputs (PNG / ICO frames / apple-touch / mono PNG / mono ICO) in one place. SVG outputs are unaffected (flattening is a raster concept). JPEG sources are already alpha=255, so the setting has no effect on them. `Message::KeepTransparencyToggled(bool)` added; old `NoOp` placeholder replaced. Persisted. 4 integration tests added (transparency preserved with `true`; all pixels alpha=255 with `false`; SVG byte-identical regardless; ICO frames all alpha=255 with `false`). Hot-path optimisation: skip f32 arithmetic for alpha=255 and alpha=0 cases. |
| **v1.21.1** | **Documentation only**: the architecture book and the first RFC document were added; no code changed. |
| **v1.22.0** | **Side-nav redesign + full English translation + snora 0.18 upgrade**: the right-side settings drawer and sidebar icon/picker overlay approach was replaced by a three-item side navigation bar (Home / Customize / Settings); each item swaps the entire main body with no drawers or popups. Home is the existing app flow (drop zone → converting → Result); Customize is the former settings drawer content rendered full-page; Settings is language and theme selection. New modules: `ui::sidebar`, `ui::customize_page`, `ui::settings_page`; deleted: `ui::picker_overlay`, `ui::bottom_nav`. Three new `MessageKey` entries (`NavHome` / `NavCustomize` / `NavSettings`) with en/ja translations. All source comments and documentation translated to English throughout all three crates (~1,550 lines across 60 `.rs` files, 3 `Cargo.toml` files, and 3 `docs/src/` Markdown files). Five `update()` state-machine smoke tests added to `app.rs` (`#[cfg(test)]` only, no `iced_test` dependency). snora dependency bumped from 0.8 → 0.18 (additive only; notable inherited improvements: toast ordering bug fixed, `snora::keyboard::dismiss_on_escape` now available for the deferred ESC feature). Doc accuracy audit: `SidebarLabel*` docs corrected, `advanced_open` vestigial status documented, `window_size` doc updated, `AdvancedToggled` doc added. |
| **v1.23.0** | **snora 0.18 upgrade + English translation + smoke tests**: snora dependency bumped from 0.8 → 0.18 (additive; toast ordering bug fixed as a side-effect, `snora::keyboard::dismiss_on_escape` now available for the deferred ESC feature). All source comments and documentation translated to English throughout all three crates (~1,550 lines across 60 `.rs` files, 3 `Cargo.toml` files, 3 `docs/src/` Markdown files). Five `update()` state-machine smoke tests added to `app.rs` with no new dependencies. Doc accuracy audit: `SidebarLabel*` docs corrected, `advanced_open` vestigial status documented, `window_size` doc updated. |
| **v1.23.1** | **Patch: workspace resolver and edition regression fix**: `[workspace] resolver` restored to `"3"` and `[workspace.package] edition` restored to `"2024"`. Both were silently downgraded to `"2"` / `"2021"` during the Cargo.toml Japanese→English translation pass in v1.22.0 and carried into v1.23.0. No code changes; build semantics are now identical to v1.21.1. |
| **v1.24.0** | **Lucide download icons + history management**: Download buttons on the Result screen (per-card and "Download all") now use `lucide::Download` rendered via `icon_element_sized` instead of the Unicode `↓` glyph. History management: `EditCancelled` (← Back) no longer clears `result_assets` or `source_asset`; they are kept until a new file is ingested. When a previous result is present on the Empty screen a "Last conversion" card appears below the drop zone showing the source file name, asset count, and a `lucide::History` "View results →" button that returns to `Screen::Result` without re-converting (`Message::ShowLastResultRequested`). Old results are automatically replaced when a new file is ingested. 2 new `MessageKey` entries (`HistoryLastConversionLabel` / `HistoryViewResultsButton`) with en/ja translations. |
| **v1.25.0** | **snora 0.25 upgrade (Snora Design System available, not yet adopted)**: snora dependency bumped from 0.18 → 0.25. The 0.18→0.25 range is additive for logolig; the only breaking change (0.24 made `Palette::roles()` test-only) does not affect logolig, which uses none of the design system. Every snora API logolig depends on (`AppLayout` builder, `Icon`, `lucide`, `Toast`/`ToastIntent`/`ToastLifetime`, `LayoutDirection`, `render`, `toast::subscription`/`sweep_expired`, `widget::icon_element_sized`) is unchanged. Notable: 0.18.1 fixed the `Icon::Lucide` rendering compile path that logolig's lucide icons rely on. The new opt-in `design` feature (iced-free token crate + button/card helpers + notice/chip/progress primitives with WCAG-AA-verified contrast and four presets including high-contrast) is **not enabled**: it is opt-in by snora's own policy (default-on pending a size/build-cost review), and migrating logolig's hand-written `button::Style` closures to the token system is optional UI/UX work, not a requirement of the version bump. No code changes; version-string bump only. |
| **v1.25.1** | **Housekeeping**: the crate directories were renamed `crates/logolig-core`, `logolig-app`, `logolig-i18n` → `crates/core`, `crates/app`, `crates/i18n` (the packages keep their names); the workspace manifest was simplified (members listed by directory, `rust-version = "1.85"`); a Windows packaging manifest (`packaging/windows/AppxManifest.xml`) was added. The Rust sources were moved, not rewritten (three test files changed by a few lines). |
| **v1.26.0** | **Microsoft app logos**: added an advanced, opt-in `ExportPlan::include_microsoft_app_logos` flag that generates `StoreLogo.png` (50×50), `Square44x44Logo.png` (44×44), `Square150x150Logo.png` (150×150), and `Wide310x150Logo.png` (310×150). The implementation keeps favicon defaults unchanged, stores the setting through the existing persisted `ExportPlan`, adds en/ja i18n strings, and uses a new contain-fit canvas helper for non-square outputs so the wide logo is centred without cropping or stretching. |
| **v1.26.1** | **Drop-zone drag/drop repair**: switched runtime event handling to `iced::event::listen_with`, added native file-hover feedback, and made the whole Empty-screen drop-zone card a file-picker button so the choose-file page remains usable when native OS file drop is unavailable. |
| **v1.26.2** | **Stability patch**: release-gate and docs stabilization after v1.26.1. The app registers the lucide icon font explicitly so snora lucide buttons render real icons, ZIP bundle entries now carry local wall-clock modified timestamps, and Wayland drag-hover visual feedback is tracked as non-blocking future work in RFC 007. |
| **v1.27.0** | **Release 1.27.0** (see `docs/release-notes/1.27.0.md`): non-square sources are fitted and centred in square outputs, with an advisory (RFC 010); ZIP identity and all-or-nothing writing (RFC 009); SVG sources no longer read files they refer to, with one advisory about images and text (RFC 015 phase 2a); `favicon.svg` tracing limited to 512 px and conversions run on a blocking thread (RFC 030); global keyboard shortcuts and a shortcut list in Settings (RFC 019 phase 2); toast lifetime follows the text length (RFC 029); snora 0.53 (RFC 028); window application ID `io.github.nabbisen.Logolig` (RFC 025); MSRV 1.90, `zip` 9, `tokio` 1.54 (RFC 024); CI with five jobs, plus an AUR source package template and a packaging CI job (RFC 020). |
| **v1.28.0** | **Keyboard and interface correctness** (see `docs/release-notes/1.28.0.md`): every control can be reached and operated without the mouse (Tab and Shift+Tab in the order of the screen, a neutral focus ring, the focused control kept in view, Enter and Space as a click, arrow keys in choice groups; RFC 027, RFC 036); one cue has one meaning: radio groups, checkboxes, an accent bar for the active page, icons instead of text glyphs, one control for the SVG conversion setting (RFC 021); the Result screen keeps "Back" and "Download all (ZIP)" in view and the Settings page scrolls (RFC 026); a result always belongs to the file the user chose, and only one file chooser opens at a time (RFC 011); a missing file dialog is reported once instead of staying silent (RFC 031); a command key never types into a text field (RFC 027); snora 0.53 → 0.65 (RFC 032, RFC 036), a notice waits while the pointer rests on it (RFC 032); a headless UI test level with a hermetic font set (RFC 035); `app.rs` and the large test files split into modules (RFC 017). Deprecated, not removed (public API, SemVer): `MessageKey::{PresetLabel, SvgConversionSimple, SvgConversionDetailed, ShortcutsLimitNote}`, `ThemeMode::next`, `ExportPlan::overrides`. |
| **v1.29.0** | **Readable and robust** (see `docs/release-notes/1.29.0.md`): a type scale, contrast of 7:1 for text and 3:1 for marks, larger targets, an Interface size setting and plain-language Customize labels (RFC 034); ingest by content with input limits, regular files only, and a refused file that leaves the previous result (RFC 014, RFC 011); "System" follows the operating system (RFC 013); web manifest input validation (RFC 012); every user-visible text is a `MessageKey`, with two source guards (RFC 016); the Sharp preset's `corner_threshold` 80 → 45 (RFC 022); the Microsoft Store version derived from the workspace version (RFC 037); AUR packaging removed and Flathub metadata prepared (RFC 020, RFC 023). Deprecated, not removed: `MessageKey::ThemeSystem`. |
| **v1.30.0** | **Distribution reach** (see `docs/release-notes/1.30.0.md`): drop-zone wording true on every system (RFC 038); the saved-file message shows the file name for a document-portal path (RFC 023, F2); a non-blocking Windows workflow that builds, runs the tests and packs an unsigned Store package, and `.gitattributes` for LF line endings (RFC 037, phase B). |

### Where the open work is recorded

The earlier "options" row of this table (Snora Design System, mobile refinements,
flatten colour, BMP input, Simplified Chinese) has been removed: it duplicated and
contradicted itself, and its RFCs have since changed state: RFC 001 (mobile UX), 002
(flatten colour) and 003 (BMP input) are in [`rfcs/archive/`](../../rfcs/archive/), and
RFC 004 (Simplified Chinese) is in [`rfcs/proposed/`](../../rfcs/proposed/). What is
planned and in what order is in [`ROADMAP.md`](../../ROADMAP.md); what each RFC decided
and its state is in [`rfcs/README.md`](../../rfcs/README.md).

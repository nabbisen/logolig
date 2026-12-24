# RFC 054: Upgrade snora 0.72 → 0.76 (controls that did not fit; legible disabled controls; one mechanical change and two layout fixes)

**Status.** Accepted (architect, 2026-12-24; a dependency upgrade the owner may veto, as RFC 047 was; the trial below is the evidence).
**Priority.** P2
**Target version.** 1.35.0 (a minor release: no public item of `logolig` or `logolig-i18n` changes; the owner authorizes the tag as always)
**Touches.** `Cargo.toml` (`snora = "0.76"`), `crates/app/src/ui/*.rs` (the 20 `snora::control` calls), `ui/sidebar.rs`, `ui/drop_zone.rs`, the headless layout tests (`crates/app/src/tests/ui_layout/*`), docs.

## Why now
snora published 0.74.0 (2026-12-22), 0.75.0 and 0.76.0 (2026-12-24). The 0.76 letter describes a fault in 0.75 and earlier: a control that does not fit is not drawn, **but Tab still stops on it and Enter presses it**. We checked our exposure: logolig has no snora dialog (the file dialogs are the system's, through the portal), the side bar has only a few items (see `NavPage`), so we were probably not hit by it. The release is still worth taking for three reasons that match the owner's philosophy ("users must not be confused"): a disabled button, chip or control is **legible** (no longer faded, with a slash; 0.73/0.74); what does not fit is **scrolled or wrapped, never lost, and never an invisible Tab stop** (0.76); and the longer we wait the more guides stack up (four between 0.72 and 0.76). We go **0.72 → 0.76 in one step**, not through 0.74.

## What the four guides say (read 2026-12-24, `nabbisen.github.io/snora/guides/`, and the 0.76.0 sources in the cargo registry)
- **0.73** removes the toast relay (`on_toast_attention`, `ToastAttention`, `toast::subscription`, `Holds`, `Toast::with_created_at`, `is_expired`). **We use none of them** (RFC 047 already removed our bookkeeping). Disabled controls are drawn with a slash, not faded, and the pointer over them is **not-allowed** (was none).
- **0.74** adds a **required last argument `direction: LayoutDirection`** to `snora::control`, `snora::design::control`, the four `button::*_maybe` and `chip::filter`. **We use `snora::control` 20 times and none of the others.** Buttons, chips and controls **with words are 44 px wider in every state** (84 px at 200 % text), so that nothing moves when they are disabled. Adds `snora::text_input` (not adopted here, see "Not in scope").
- **0.75** adds a pressed-control ring and deprecates `FocusTokens::ring_color`/`new` and `keeps_place` (we use none). A control disabled while focused lets go of focus.
- **0.76** makes dialogs, side bars and inline menus **scroll**, headers, breadcrumbs and notices **continue on a further line**, long names break between words (inside a word only if it is wider than its line); a control laid out under 1 px is **not a Tab stop and cannot be pressed**. No code change is asked of an application that has no row too wide for its window.
- **iced:** 0.14 as now. **MSRV:** crates.io shows `rust-version` 1.88 for 0.74 to 0.76; ours is above it.

## Trial evidence (architect, scratch worktree, nothing committed; 2026-12-24)
1. `snora = "0.76"`, `cargo check --workspace --tests`: **exactly 20 errors, all `snora::control` taking one argument** (sidebar 2, drop zone 2, advanced drawer 3, converting 1, result view 4, and 8 in tests). Nothing else breaks; no deprecation warning. Our application is left to right in both languages (the window already says `LayoutDirection::Ltr` in `shell.rs` and `choice.rs`), so the argument is `LayoutDirection::Ltr`.
2. With a one-function helper for that argument, **`cargo test --workspace`: 451 passed, 5 failed, 2 ignored** (the 2 are as before). All 5 failures are in the headless layout matrix (RFC 035), which is exactly what it is for:
   - **Real regression 1, drop zone.** `drop_zone_text::the_card_text_is_inside_the_card_and_not_clipped…`: at **360×480** (the smallest window) the card's text "Secondary" and "Accepted formats" are laid out **0 px high** (En) or clipped out of the card (Ja, also 640×480 Ja: 405×36 text, `DropZoneAcceptedFormats` 0 high). With 0.72 the same test passes: the text was 131×55 there. The user would see an empty card.
   - **Real regression 2, navigation.** `type_scale::no_navigation_label_wraps`: Japanese **"カスタマイズ"** is 36.4 px high on desktop: it **wraps** in the 112 px side bar (the 44 px of slash room is taken from the label). Our rule since RFC 034/035 is that no navigation label wraps.
   - **Three test expectations that encoded the old behaviour** (not defects): `tab_stops::every_interactive_area_is_a_tab_stop…` (16 findings: the disabled "System" radio group of the Result preview picker, drawn with a slash "/", is now "clickable and no Tab stop" because the probe counts any pointer reaction as clickable and the pointer there is now **not-allowed**), `every_radio_group_is_found_and_a_disabled_one_is_no_stop_and_shows_no_hand` (same cause: expected `Nowhere`, got `WholeRow`), `a_radio_option_without_the_hand_is_reported` (the probe's own self-test; the developer finds why it now reports 0).
3. The matrix passes everywhere else: no overflow of the Result page, the Customize page, the bottom bar at 360 px, at every window size, in both languages and at the interface sizes the matrix has. (It is a layout test, not a picture: see job U2.)

## Decisions (the architect's; the owner may overrule)
- **D1: one step to 0.76**, target **1.35.0**, one development line; no 0.73–0.75 stops.
- **D2: the argument is written once.** One small function in `ui` (`control(content)`) gives `LayoutDirection::Ltr`; the 20 calls use it (and the tests that test snora itself keep `snora::control(…, LayoutDirection::Ltr)`). The day the application has a right-to-left language the one function becomes the one place that knows it.
- **D3: the two regressions are fixed in our layout, not by loosening the tests.** The invariants stay: **no navigation label wraps**; **the drop-zone card's text is drawn inside the card at every size**. How (a wider side bar, less padding, a shorter label, a different card construction) is decided with measurements by the developer; the least change that keeps every matrix test unchanged wins.
- **D4: the probe learns the new pointer.** A disabled control shows **not-allowed**: the tests say so positively (a disabled control has the not-allowed pointer, is not a Tab stop, is not "clickable"); the old "shows no hand" becomes "shows no hand, and shows not-allowed". Red first.
- **D5: snora's own text input is not adopted now** (see below).

## Jobs
**U1 (adoption, one commit):** bump, D2, the probe (D4), the two fixes (D3), tests red first for what changed; gates; nothing red is ever pushed, so the two regressions are fixed in the same commit as the bump.
**U2 (the real window, after U1's approval):** the application is started and looked at on niri (the xdotool/wtype notes in `reference-gui-testing-niri`): every screen at 360×480, the default window, and the largest interface size, in English and Japanese; the toolbars are 44 px wider, so the eyes decide what a picture test cannot. Whether `docs/assets/screenshot-01.png` must be retaken is decided there (it is hashed at the tag and read by Flathub: if the Result screen looks different enough to mislead, the release procedure's screenshot step is part of the release, not of this RFC).
Release notes for 1.35.0 name the upgrade and the one visible change (wider buttons, legible disabled controls), in the owner's plain-language style; the release itself is the owner's decision.

## Not in scope
- **`snora::text_input`** (an edge, a hint and a disabled value that are legible without styling). We have two iced text fields (the custom size and the manifest fields). Adopting it is a separate, small RFC if the owner wants it; "less is more" says not in the same release as a layout change of this size.
- Any change of the Windows or Flathub packaging (the MetaInfo version and release entry follow the release procedure).
- A right-to-left language.

## Risk
Medium-low and bounded: the compile change is mechanical (20 sites), the two real regressions are known with numbers, and the matrix that found them is the same one that will prove them fixed. The remaining unknown is what only eyes see (U2). A dependency upgrade can be vetoed by the owner before U1 starts; nothing is released by this RFC.

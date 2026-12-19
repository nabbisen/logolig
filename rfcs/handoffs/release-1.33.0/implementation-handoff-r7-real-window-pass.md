# Developer Handoff — Release 1.33.0, job R7: one real-window pass on the release binary

Role and rules as always (relative `cd`, English only, **stop only the programs you started, by pid**, nothing left in `/tmp`). The owner authorized this pass on 2026-12-19 and keeps the desktop **active and unlocked** while it runs; **wait for the architect's word "desktop ready" before any window opens** (the owner is told by the architect). Reference: `rfcs/handoffs/release-1.32.0/implementation-handoff.md` (section 2, item 4) and `rfcs/handoffs/release-1.31.0/implementation-handoff-r4c-last-pass.md`, and the 1.32.0 scripts and captures in `.git-exclude/review-request/release-1.32.0-candidate/evidence/` (`r5-host.sh`, `r5-ja.sh`, `r5-analyse-toasts.sh`, `pictures/`). Lessons that bind: **a nested compositor run must prove its key path first (a visible key before any plan)**; rehearse every helper and box on saved captures before a window opens and say what the rehearsal showed; calibrate every "no change" check against a known change in the same run; stop at the first anomaly; **one pass per backend, no repeat without the architect's words**; focus checked before every key; isolated `XDG_CONFIG_HOME` / `XDG_STATE_HOME`; one instance, by pid; `scripts/gui-session.sh`. Wayland backend with `wtype`; X11 (`env -u WAYLAND_DISPLAY`) with `xdotool`.

## Build under test
The release binary built from the current `main` (`git log -1` and its sha256 in the report; `cargo build --release --locked -p logolig-app`). Code is as at `a7ac5e7`; later commits change versions and documents only.

## Before any window (no desktop needed)
1. **Prepare the files and measure them outside a window.**
   - `slow.svg`: an SVG that converts in **10 to 20 s** and stays well under 1 GiB (the "long path repeated through nested `<use>`" shape of `.git-exclude/reviewed/rfc-045-s2-review-2026-12-08.md`, smaller; the renderer is now 0.51: it may be faster, so re-measure). Measure its time with the library in a scratch program or the real worker, and say how long and how much memory.
   - `tile.svg`: `.git-exclude/upstream/resvg/send/draft/pattern-tile.svg` (stopped for memory in well under a second).
   - `plain.svg` / `plain.png`: ordinary small files (a result to keep on screen).
2. **The evidence plan, stated before you start**: one machine check and at most one picture per question below, and the rehearsal result.

## Questions (one pass per backend unless said)
- **Q1, Cancel (both backends):** (a) with nothing loaded before: load `slow.svg`, click **Cancel**: the start screen returns, **no toast, no error text**, and within 1 s no `--svg-worker` process exists. (b) With a result on screen (load `plain.svg` first), load `slow.svg`, press **Escape**: the earlier result is back, no toast, no worker left. (c) Keyboard: Tab reaches **Cancel** (focus ring visible, drawn in full), Enter and Space activate it. Capture the Converting screen once (EN).
- **Q2, closing during a conversion (both backends; the 1.32.0 anomaly):** load `slow.svg`, close the window with the window manager's close. Record at **1 s intervals for 20 s**: window still on screen; compositor still lists it; `pgrep -x logolig`; `pgrep -f -- --svg-worker`; resident memory. Say whether the window vanishes at once and whether the program and its worker are gone, and after how long. **Kill by pid, yours only, anything still running at the end** and say so.
- **Q3, the complexity sentence (Wayland, EN and JA; then X11 once, EN):** load `tile.svg`: the conversion ends in about a second with **one** toast: EN "This SVG is too complex to convert. Simplify the drawing, or export it as a PNG and load that." / JA 「この SVG は複雑すぎるため、変換できませんでした。…」; the screen you came from is back (with a result on screen first: that result intact). At the default size and at **360 × 480**: the toast is not cut off, readable. Report the exact texts seen. (The other sentence, "could not be run", needs a broken worker: not provoked here; say so.)
- **Q4, open from 1.32.0 (Wayland):** (a) **focus ring at the window edge, 360 × 480:** Tab to the bottom bar's outer buttons; the ring is drawn in full (count ring pixels on all four sides against the same control at the usual size). (b) **three long toasts at once at 360 × 480** (three rejected files in a row): only the newest that fit are shown, none runs past the bottom of the window, an older one appears when a newer one closes and then stays for its normal time (note how long).
- **Q5, a short look (Wayland):** the **Surface group** of the Checker preview when it is disabled (the owner kept its new slashed look): one crop; say whether the chosen option can be told from the others at a glance.
- **Q6, the Converting screen in Japanese (Wayland):** the Cancel button reads 「キャンセル」, the text is not cut at 360 × 480.

## Stop conditions
The first anomaly (a window that does not take the key, a foreign window, memory below 3 GB free, a worker or program that outlives the end of a question): stop, kill by pid what you started, report. Do not fix any defect found here; do not repeat a pass.

## Prohibited
Any change to the repository; a Flathub or Store action; a tag or release; killing a process you did not start; a second pass; leaving a worker or program running.

## Delivery
`.git-exclude/review-request/release-1.33.0-real-window/README.md` (report only its path): when the windows opened and closed, the binary's sha256, the rehearsal, per question the backend, the machine check, the picture name and what you saw (exact texts), the 1 s records of Q2, and what you could not do.

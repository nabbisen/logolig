# Developer Handoff — Release 1.31.0, job R4c: the last real-window pair, after an offline rehearsal

Role and rules as always. Governing: [R4](./implementation-handoff.md), [R4b](./implementation-handoff-r4b-real-pass-repeat.md); review of R4b: `.git-exclude/reviewed/release-1.31.0-real-pass-repeat-review-2026-12-01.md`. **The architect's words: one more run of A and one of B, and nothing after them.** The R4b report is accepted as honest and complete about its stops; the two stops were again script errors, so this job's first part has **no window at all**.

## Part 1, the rehearsal (no window opens; its output is part of the report)
Replay the **detection and arithmetic** of both scripts over saved captures with the project's replay approach (`scripts/gui-verify-test.sh` shows how: the same functions, stub `key` and `capture` so that `capture` copies the next saved PNG):
- **A:** the real `find_ring` over `evidence/captures-a-wayland-stopped/hdr-tab1…30.png` (base `01-customize.png`, box `HDR`, scale 1.1996, min 800): it must stop at **Tab 14 with 4,710 px**, with no earlier hit. Then replay `ring_stays` over **synthetic** cases built from the same captures (`after` = the ringed capture: must pass; `after` = the no-focus capture: must fail with "the ring is not there"; `after` = a capture where the ring is on another control: must fail). Show the three outcomes.
- **B:** replay `find_ring_back` and `small` over `captures-b-x11-stopped/` as far as they exist (the `h-back1…6` series, whose ring is on the stop before the header: the function must **not** call it the header), and state in one sentence which key sequence puts the ring on the header (Tab once after the clicks, then Shift+Tab once), and why (Tab carries on from the clicked control).
- **Both scripts:** `bash -n`, `shellcheck` if installed, and read every `local` and loop variable against the functions called from the loop (the R4b stop was a loop variable `i` shared with `capture`).
**If any rehearsal result is not as stated, fix the script and rehearse again; do not open a window until all of them are.**

## Part 2, the two runs (once each)
As in R4b: the same questions Q1, Q2, Q4, the calibration in the same run, `scripts/gui-session.sh`, isolated `XDG_*`, one instance by pid, focus checked before every key, stop at the first anomaly, clean up. The binary: build from `git archive HEAD` as before (report size and sha256; it should equal `6f7b6f6c…`). Windows open on the owner's desktop for a few minutes (the owner has been told).

## Part 3, the notes
As R4b says: only the real-window sentences of `docs/release-notes/1.31.0.md`, exactly what the runs showed with the calibrated numbers (including "stopped at …, not checked" for anything that did not run); commit, fmt and `scripts/check-rfcs.sh`, CI green.

## Prohibited
Any run after these; code or test changes; edits to `rfcs/`, `ROADMAP.md`, `packaging/`; claims without evidence. **Questions and decisions go in the README, not in chat.**

## Delivery
`.git-exclude/review-request/release-1.31.0-last-pass/README.md` (report only its path): the rehearsal outputs, the sha256, the calibration number per run, Q1, Q2, Q4 per control, the notes commit and its CI, anything not verified.

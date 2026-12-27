# Developer Handoff — RFC 054, job U2: the real window after the upgrade (eyes, not tests)

**Start only after job U1 (reissued after U0) is approved** (no concurrent jobs). Same rules as always; nothing is tagged, released or published; the architect works in the same tree.

## Why
The headless matrix (RFC 035) proves sizes, Tab stops and clipping, not how the screens look. In snora 0.74 every button, chip and control **with words is 44 px wider (84 px at 200 % text)** and disabled controls are drawn with a slash: some screens will look different. The owner's rule is that users must not be confused: someone has to look.

## The job
Using the project's real-window method (`reference-gui-testing-niri`: xdotool for keys on XWayland, wtype, an isolated config directory so the owner's settings are not touched), start the application built by U1 and take pictures of, in **English and Japanese**, at **360×480**, the default window size and the largest interface size: the Home screen (drop zone, with and without the history card), Converting, Result (preview closed and open; Save buttons; "Save all"), Customize (the "Advanced settings" header, "+ Add another size", "Reset to defaults"), Settings. Also one **disabled** control of each kind that exists (a disabled Save? the disabled radio group of the Result preview picker, "System").
Put the pictures in `.git-exclude/review-request/rfc-054-u2/` (untracked) with a short table: screen, size, language, what you see, anything that looks cut, crowded, misaligned, or that a user could misread (a slash that reads as text, a label that reads as disabled when it is not). **Do not fix anything in this job**: list findings, ranked. If something is plainly broken (a control not reachable, text cut), say so first.
Also compare `docs/assets/screenshot-01.png` with the new Result screen at the same size: say whether it still tells the truth (the MetaInfo and Flathub read it at the tag). Do not retake it; the architect decides.

Report: `.git-exclude/review-request/rfc-054-u2/README.md` (report only its path). Keep it short.

## Added by the 0.77 amendment: the keyboard, by hand
snora 0.77 answers Tab and Shift+Tab inside `render`. On a real Wayland session (niri; real keyboard through `wtype` or the keys of the session, as the notes say), with the English and the Japanese interface and one text field focused: Tab and Shift+Tab through **every screen** (Home, Converting, Result with the preview open, Customize with the advanced drawer open, Settings): focus moves **once** per press, in order, never lands on a control that is not drawn, never leaves the focused control out of sight in a scrolled page (say which page, which size), and leaves a focused text field with its text kept. snora's guide says it does not know what a Wayland system sends while a word is being composed: try Tab during Japanese input composition if an input method is available, and say what happened (findings only).

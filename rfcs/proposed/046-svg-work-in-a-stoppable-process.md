# RFC 046: SVG work in a process that can be stopped

**Status.** Proposed (P2). **The owner approved a spike on 2026-12-14** ("Accepted as recommended"), to start after 1.32.0 is released; the RFC is accepted only when the spike has answered the open questions below. The release 1.32.0 found that closing the window during a long conversion leaves a frozen window on Wayland until the job ends, and an invisible running process on X11 (real-window pass, 2026-12-14).
**Target version.** future v1.x (not 1.32.0)
**Author.** nabbisen / Claude
**Created.** 2026-12-08

## Summary
Parse and draw SVG input in a child process of the program, which the parent stops when it takes too long or needs too much memory, and which the user can cancel. It is the one way found to bound the cost of a hostile or very complex SVG.

## Background
RFC 045 holds pictures inside an SVG to the program's picture limits. The rest of an SVG is not bounded: a long path repeated through nested `<use>` (98 KB: 23.6 s, 1.9 GB), markers on many vertices (100 KB: 936 MB), and a data URL decoded once per `<use>` (2.8 MB: 16.9 s per parse). Looking for shapes in the file does not work (RFC 045, "S2 result"). A thread cannot be stopped from outside; a process can.

**How serious it is.** The user has to open the file. There is no network and the project forbids `unsafe`. The harm is a program that stops being useful, or a machine short of memory until the program is closed or killed.

## External design
Nothing new for an ordinary file. For one that runs past the limit: the conversion ends with one error sentence ("this drawing is too complex"). While a conversion runs, a **Cancel** control.

## Internal design
The application starts its own executable in a worker mode, sends the SVG bytes on standard input and reads rasters and the SVG report on standard output. The parent keeps a time limit and, on Linux, watches the worker's memory in `/proc` and stops it past a limit. No new dependency and no `unsafe` is the aim. The libraries `logolig` and `logolig-i18n` keep their current behaviour and API; the isolation belongs to the application.

## Open questions (a spike answers them before this can be accepted)
- The cost of starting a process and moving the rasters, on an ordinary logo.
- Behaviour inside the Flatpak sandbox, and on Windows (a time limit works everywhere; a memory limit may not).
- Whether closing the window during a long conversion ends the process today (to be checked in the 1.32.0 real-window pass).
- Whether raster input needs the same treatment (it is already bounded by RFC 014).

## Security considerations
The worker has the same rights as the program: this bounds cost, it is not a sandbox. The messages between the two processes are parsed with fixed sizes and refused when they do not fit.

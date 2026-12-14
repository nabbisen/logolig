# Developer Handoff — RFC 037, job B3: the Windows program opens no console window

Role and rules as always (commits on `main`, gates chained with `&&` and their exit status tested, `git log origin/main..` before every push, relative `cd`, wait for CI, no tag, no release). Governing RFC: [RFC 037](../../accepted/037-microsoft-store-packaging-automation.md). **Small; runs after RFC 047 S2, or in any gap the architect names.** Found by the RFC 046 spike.

## The defect
No `windows_subsystem` attribute exists, so the Windows release build is a **console** program: started from Explorer or the Start menu it opens an empty console window beside the application. Read from the sources; never run on Windows.

## Job (one commit)
1. In `crates/app/src/main.rs`: `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]`. Say what is lost (standard error in a release build on Windows) and check the program has no command-line output that a Windows user relies on (grep `println!`, `eprintln!`, `std::env::args`).
2. **Prove it on the built executable:** a step in `.github/workflows/windows-package.yml` that reads the PE header's subsystem field of `logolig.exe` and fails unless it is 2 (Windows GUI). No new action or tool download. Red first: show the step failing on a build without the attribute (a workflow run on the commit before, or the script on a saved console executable; say which).
3. The architect starts the Windows workflow; do not.

## Gates
The usual ones; CI green.

## Delivery
`.git-exclude/review-request/rfc-037-b3/README.md` (report only its path).

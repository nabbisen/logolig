//! RFC 051 (the crate names change, the program does not): what the user and the system see of the program is
//! derived from the **binary's file name**, so that name is pinned here. The settings folder is
//! `<config dir>/<the executable's file stem>` (`app-json-settings`, `ConfigManager::new`); the worker is started from
//! the program's own image (`/proc/self/exe`), whatever its name. The application id is pinned by
//! `window/tests.rs` (`APP_ID`), and the worker's protocol by `worker_process.rs`.
//! `env!("CARGO_BIN_EXE_logolig")` does not even compile if the binary is called anything else.

use std::path::Path;

#[test]
fn the_binary_is_called_logolig_so_the_settings_folder_and_the_desktop_file_stay_the_same() {
    let binary = Path::new(env!("CARGO_BIN_EXE_logolig"));
    assert_eq!(
        binary.file_stem().and_then(|stem| stem.to_str()),
        Some("logolig")
    );
}

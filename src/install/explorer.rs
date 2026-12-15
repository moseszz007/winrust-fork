//! rust-explorer: the file manager that replaces Explorer as folder handler and (with rs-shell) as the shell.
use crate::*;

mod dword_snapshot;
mod service_state;

pub(crate) fn rx_dir() -> PathBuf {
    program_files().join("rust-explorer")
}

mod folder_backup;

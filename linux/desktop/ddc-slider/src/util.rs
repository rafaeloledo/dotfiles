//! XDG runtime paths (delegated to `yorha-ui`).

use std::path::PathBuf;

pub fn runtime_file(name: &str) -> PathBuf {
    yorha_ui::paths::runtime_file(name)
}

//! Atomic storage for `data.json`.
//!
//! The core crate never touches the filesystem. The GUI owns the file and
//! writes it through a temporary file followed by `rename`, so a power loss
//! during a write cannot leave a half-written ledger behind.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use whowhom_core::Store;

pub const APP_DIR: &str = "harbour-whowhom";

pub struct Storage {
    path: PathBuf,
}

impl Storage {
    pub fn new() -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            path: home.join(".local/share").join(APP_DIR).join("data.json"),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load the store. A missing file is a normal first run; a damaged file is
    /// reported so the user can see it instead of silently losing everything.
    pub fn load(&self) -> Result<Store, String> {
        match fs::read_to_string(&self.path) {
            Ok(text) => {
                Store::from_json(&text).map_err(|error| format!("{}: {error}", self.path.display()))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Store::default()),
            Err(error) => Err(format!("{}: {error}", self.path.display())),
        }
    }

    /// Write the whole store atomically. The temporary file lives next to the
    /// target so `rename` stays on the same filesystem and is atomic.
    pub fn save(&self, store: &Store) -> Result<(), String> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| "data.json has no parent directory".to_string())?;
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;

        let json = store
            .to_json()
            .map_err(|error| format!("could not serialize the data: {error}"))?;

        let tmp = self.path.with_extension("json.tmp");
        {
            let mut file =
                fs::File::create(&tmp).map_err(|error| format!("{}: {error}", tmp.display()))?;
            file.write_all(json.as_bytes())
                .map_err(|error| format!("{}: {error}", tmp.display()))?;
            file.sync_all()
                .map_err(|error| format!("{}: {error}", tmp.display()))?;
        }

        fs::rename(&tmp, &self.path).map_err(|error| {
            let _ = fs::remove_file(&tmp);
            format!("{}: {error}", self.path.display())
        })
    }
}

impl Default for Storage {
    fn default() -> Self {
        Self::new()
    }
}

//! Workspaces: named groups of repositories and folders, each with its own identity.

use crate::git::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Identity {
    pub name: String,
    pub email: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub path: String,
    /// repo or folder.
    pub kind: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub color: String,
    /// Used for commits in repositories that do not set their own user.email.
    pub identity: Option<Identity>,
    /// GitHub login used for pull requests and HTTPS sign-in through gh.
    pub github_user: Option<String>,
    pub entries: Vec<Entry>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub workspaces: Vec<Workspace>,
    pub active: String,
    /// Interface preferences; owned by the front end.
    pub settings: serde_json::Value,
}

pub struct Store {
    file: PathBuf,
    config: Mutex<Config>,
}

impl Store {
    pub fn open(dir: Option<PathBuf>) -> Self {
        let dir = dir
            .or_else(|| std::env::var_os("GITTY_CONFIG_DIR").map(PathBuf::from))
            .or_else(|| dirs::config_dir().map(|d| d.join("gitty")))
            .unwrap_or_else(|| PathBuf::from(".gitty"));
        let file = dir.join("gitty.json");
        let config = match std::fs::read_to_string(&file) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_else(|_| {
                // Never overwrite a file we could not read.
                let _ = std::fs::rename(&file, dir.join("gitty.broken.json"));
                Config::default()
            }),
            Err(_) => Config::default(),
        };
        Store { file, config: Mutex::new(config) }
    }

    pub fn get(&self) -> Config {
        self.config.lock().unwrap().clone()
    }

    pub fn find(&self, id: &str) -> Option<Workspace> {
        self.config.lock().unwrap().workspaces.iter().find(|w| w.id == id).cloned()
    }

    pub fn set(&self, next: Config) -> Result<()> {
        let mut cur = self.config.lock().unwrap();
        let dir = self.file.parent().ok_or_else(|| Error::new("No settings folder."))?;
        std::fs::create_dir_all(dir)?;
        let tmp = self.file.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&next)?)?;
        std::fs::rename(&tmp, &self.file)?;
        *cur = next;
        Ok(())
    }
}

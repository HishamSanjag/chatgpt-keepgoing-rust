//! Persistent configuration stored at `%LOCALAPPDATA%\AutoResume\config.json`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const APP_DIR_NAME: &str = "AutoResume";

pub fn default_app_dir() -> PathBuf {
    let base = dirs::data_local_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join(APP_DIR_NAME);
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn log_dir_in(base: &Path) -> PathBuf {
    let dir = base.join("logs");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WatchedConversation {
    pub project: String,
    pub thread: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub poll_seconds: u64,
    pub auto_resume: bool,
    pub locked_project: String,
    pub locked_thread: String,
    pub watched_conversations: Vec<WatchedConversation>,
    pub retry_window_minutes: u32,
    pub cooldown_seconds: u64,
    pub stale_grace_seconds: u64,
    pub log_retention_days: i64,
    pub continue_text: String,
    pub language: String,
    pub blocked_confirm_polls: u32,
    pub follow_open_thread: bool,
    pub autostart: bool,
    pub notify_enabled: bool,
    pub update_manifest_url: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            poll_seconds: 60,
            auto_resume: false,
            locked_project: String::new(),
            locked_thread: String::new(),
            watched_conversations: Vec::new(),
            retry_window_minutes: 10,
            cooldown_seconds: 90,
            stale_grace_seconds: 90,
            log_retention_days: 30,
            continue_text: "Continue".to_string(),
            language: "en".to_string(),
            blocked_confirm_polls: 3,
            follow_open_thread: false,
            autostart: false,
            notify_enabled: true,
            update_manifest_url: String::new(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        Self::load_from(&default_app_dir())
    }

    pub fn load_from(dir: &Path) -> Self {
        let path = dir.join("config.json");
        if !path.exists() {
            let cfg = Self::default();
            let _ = cfg.save_to(dir);
            return cfg;
        }
        let mut cfg: Config = match fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        };
        if cfg.watched_conversations.is_empty() && !cfg.locked_thread.trim().is_empty() {
            cfg.watched_conversations.push(WatchedConversation {
                project: cfg.locked_project.clone(),
                thread: cfg.locked_thread.clone(),
                enabled: true,
            });
            let _ = cfg.save_to(dir);
        }
        cfg
    }

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&default_app_dir())
    }

    pub fn save_to(&self, dir: &Path) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let path = dir.join("config.json");
        let tmp = dir.join("config.json.tmp");
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        fs::write(&tmp, json)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    fn sync_locked_from_watched(&mut self) {
        if let Some(first) = self.watched_conversations.iter().find(|w| w.enabled) {
            self.locked_project = first.project.clone();
            self.locked_thread = first.thread.clone();
        } else if let Some(first) = self.watched_conversations.first() {
            self.locked_project = first.project.clone();
            self.locked_thread = first.thread.clone();
        } else {
            self.locked_project.clear();
            self.locked_thread.clear();
        }
    }

    pub fn add_watched(&mut self, project: &str, thread: &str) -> bool {
        let t = thread.trim();
        if t.is_empty() {
            return false;
        }
        if let Some(existing) = self.watched_conversations.iter_mut().find(|w| w.thread == t) {
            let mut changed = false;
            if !project.is_empty() && existing.project != project {
                existing.project = project.to_string();
                changed = true;
            }
            if !existing.enabled {
                existing.enabled = true;
                changed = true;
            }
            self.sync_locked_from_watched();
            return changed;
        }
        self.watched_conversations.push(WatchedConversation {
            project: project.to_string(),
            thread: t.to_string(),
            enabled: true,
        });
        self.sync_locked_from_watched();
        true
    }

    pub fn remove_watched(&mut self, thread: &str) -> bool {
        let before = self.watched_conversations.len();
        self.watched_conversations.retain(|w| w.thread != thread);
        let changed = self.watched_conversations.len() != before;
        if changed {
            self.sync_locked_from_watched();
        }
        changed
    }

    pub fn set_watched_enabled(&mut self, thread: &str, enabled: bool) -> bool {
        let mut changed = false;
        if let Some(w) = self.watched_conversations.iter_mut().find(|w| w.thread == thread) {
            if w.enabled != enabled {
                w.enabled = enabled;
                changed = true;
            }
        }
        if changed {
            self.sync_locked_from_watched();
        }
        changed
    }

    pub fn lock(&mut self, project: &str, thread: &str, dir: &Path) {
        self.locked_project = project.to_string();
        self.locked_thread = thread.to_string();
        if !thread.trim().is_empty() {
            self.add_watched(project, thread);
        }
        let _ = self.save_to(dir);
    }
}

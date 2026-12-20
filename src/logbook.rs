//! Daily JSONL logbook with automatic retention pruning and live UI streaming.

use chrono::{Duration, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::config::{default_app_dir, log_dir_in};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogRecord {
    pub ts: String,
    pub level: String,
    pub event: String,
    #[serde(flatten)]
    pub fields: Map<String, Value>,
}

type LogCallback = Arc<dyn Fn(&LogRecord) + Send + Sync>;

pub struct LogBook {
    dir: PathBuf,
    retention_days: i64,
    lock: Mutex<()>,
    recent: Mutex<Vec<LogRecord>>,
    on_write: Mutex<Option<LogCallback>>,
}

impl LogBook {
    pub fn new(retention_days: i64) -> Self {
        Self::in_dir(log_dir_in(&default_app_dir()), retention_days)
    }

    pub fn in_dir(dir: PathBuf, retention_days: i64) -> Self {
        let _ = fs::create_dir_all(&dir);
        let lb = Self {
            dir,
            retention_days: retention_days.max(1),
            lock: Mutex::new(()),
            recent: Mutex::new(Vec::new()),
            on_write: Mutex::new(None),
        };
        lb.prune();
        lb.load_recent(50);
        lb
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn set_on_write<F>(&self, cb: F)
    where
        F: Fn(&LogRecord) + Send + Sync + 'static,
    {
        if let Ok(mut guard) = self.on_write.lock() {
            *guard = Some(Arc::new(cb));
        }
    }

    pub fn recent_records(&self) -> Vec<LogRecord> {
        self.recent.lock().map(|g| g.clone()).unwrap_or_default()
    }

    fn prune(&self) {
        let cutoff = (Local::now() - Duration::days(self.retention_days)).date_naive();
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.ends_with(".jsonl") || name.len() < 10 {
                continue;
            }
            if let Ok(day) = NaiveDate::parse_from_str(&name[..10], "%Y-%m-%d") {
                if day < cutoff {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }

    fn load_recent(&self, max_items: usize) {
        let today = Local::now().format("%Y-%m-%d").to_string();
        let path = self.dir.join(format!("{today}.jsonl"));
        let Ok(content) = fs::read_to_string(path) else {
            return;
        };
        let mut parsed: Vec<LogRecord> = content
            .lines()
            .filter_map(|line| serde_json::from_str::<LogRecord>(line).ok())
            .collect();
        if parsed.len() > max_items {
            parsed = parsed.split_off(parsed.len() - max_items);
        }
        if let Ok(mut guard) = self.recent.lock() {
            *guard = parsed;
        }
    }

    pub fn write(&self, level: &str, event: &str, fields: Map<String, Value>) -> LogRecord {
        let now = Local::now();
        let ts = now.format("%Y-%m-%dT%H:%M:%S%:z").to_string();
        let mut clean = Map::new();
        for (k, v) in fields {
            if !v.is_null() {
                clean.insert(k, v);
            }
        }
        let rec = LogRecord {
            ts,
            level: level.to_string(),
            event: event.to_string(),
            fields: clean,
        };

        if let Ok(line) = serde_json::to_string(&rec) {
            if let Ok(_g) = self.lock.lock() {
                let path = self.dir.join(format!("{}.jsonl", now.format("%Y-%m-%d")));
                if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
                    let _ = writeln!(file, "{line}");
                }
            }
        }

        if let Ok(mut guard) = self.recent.lock() {
            guard.push(rec.clone());
            if guard.len() > 100 {
                let drain = guard.len() - 100;
                guard.drain(0..drain);
            }
        }

        let cb = self.on_write.lock().ok().and_then(|g| g.clone());
        if let Some(f) = cb {
            f(&rec);
        }

        rec
    }
}

#[macro_export]
macro_rules! log_fields {
    () => {
        serde_json::Map::new()
    };
    ($($k:expr => $v:expr),+ $(,)?) => {{
        let mut m = serde_json::Map::new();
        $(
            m.insert($k.to_string(), serde_json::json!($v));
        )+
        m
    }};
}

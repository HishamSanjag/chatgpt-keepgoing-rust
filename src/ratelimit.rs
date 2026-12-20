//! Read-only parser for Codex local session records (`~/.codex/sessions/**/*.jsonl`).
//!
//! Unlike the reference implementation that only scanned the last 3 calendar day
//! directories (`YYYY/MM/DD`), this walks the sessions directory and picks the
//! most recently modified `.jsonl` files, so long-lived threads updated today are
//! never missed.

use chrono::{DateTime, Local, TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const MAX_TAIL_BYTES: u64 = 2 * 1024 * 1024;
const MAX_FILES_TO_SCAN: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QuotaWindow {
    pub used_percent: Option<f64>,
    pub remaining_percent: Option<f64>,
    pub window_minutes: Option<i64>,
    pub resets_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QuotaBalance {
    pub ok: bool,
    pub error: Option<String>,
    pub plan_type: Option<String>,
    pub limit_id: Option<String>,
    pub five_hour: Option<QuotaWindow>,
    pub weekly: Option<QuotaWindow>,
    pub credits_balance: Option<Value>,
    pub observed_at: Option<String>,
    pub source: Option<String>,
}

pub fn sessions_root() -> PathBuf {
    let base = std::env::var("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join(".codex")
        });
    base.join("sessions")
}

fn collect_jsonl_files(dir: &Path, out: &mut Vec<(SystemTime, PathBuf)>, depth: usize) {
    if depth > 6 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            collect_jsonl_files(&path, out, depth + 1);
        } else if meta.is_file() {
            if path.extension().and_then(|s| s.to_str()) == Some("jsonl") {
                let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                out.push((mtime, path));
            }
        }
    }
}

fn read_tail_lines(path: &Path) -> std::io::Result<Vec<String>> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    let truncated = size > MAX_TAIL_BYTES;
    if truncated {
        file.seek(SeekFrom::Start(size - MAX_TAIL_BYTES))?;
    }
    let mut buf = Vec::new();
    file.read_to_end(&mut buf)?;
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<String> = text.split('\n').map(|s| s.to_string()).collect();
    if truncated && !lines.is_empty() {
        lines.remove(0);
    }
    Ok(lines)
}

fn find_rate_limits(node: &Value) -> Option<&Value> {
    match node {
        Value::Object(map) => {
            if let Some(rl) = map.get("rate_limits") {
                if rl.is_object() {
                    return Some(rl);
                }
            }
            for v in map.values() {
                if let Some(found) = find_rate_limits(v) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => {
            for v in arr {
                if let Some(found) = find_rate_limits(v) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn parse_window(raw: Option<&Value>) -> Option<QuotaWindow> {
    let obj = raw?.as_object()?;
    let used = obj.get("used_percent").and_then(|v| v.as_f64());
    let remaining = used.map(|u| (100.0 - u).clamp(0.0, 100.0));
    let minutes = obj.get("window_minutes").and_then(|v| v.as_i64());
    let resets_at = obj
        .get("resets_at")
        .and_then(|v| v.as_f64())
        .and_then(|ts| Local.timestamp_opt(ts as i64, 0).single())
        .map(|dt| dt.format("%Y-%m-%dT%H:%M:%S%:z").to_string());

    Some(QuotaWindow {
        used_percent: used,
        remaining_percent: remaining,
        window_minutes: minutes,
        resets_at,
    })
}

pub fn parse_record(payload: &Value, observed_at: Option<String>) -> Option<QuotaBalance> {
    let obj = payload.as_object()?;
    let five = parse_window(obj.get("primary"));
    let week = parse_window(obj.get("secondary"));
    if five.is_none() && week.is_none() {
        return None;
    }
    let credits_balance = obj
        .get("credits")
        .and_then(|c| c.as_object())
        .and_then(|c| c.get("balance"))
        .cloned();

    Some(QuotaBalance {
        ok: true,
        error: None,
        plan_type: obj.get("plan_type").and_then(|v| v.as_str()).map(String::from),
        limit_id: obj.get("limit_id").and_then(|v| v.as_str()).map(String::from),
        five_hour: five,
        weekly: week,
        credits_balance,
        observed_at,
        source: None,
    })
}

pub fn read_limits() -> QuotaBalance {
    read_limits_from(&sessions_root())
}

pub fn read_limits_from(root: &Path) -> QuotaBalance {
    if !root.is_dir() {
        return QuotaBalance {
            ok: false,
            error: Some("No Codex sessions directory found".to_string()),
            ..Default::default()
        };
    }

    let mut files = Vec::new();
    collect_jsonl_files(root, &mut files, 0);
    files.sort_by(|a, b| b.0.cmp(&a.0));

    for (mtime, path) in files.into_iter().take(MAX_FILES_TO_SCAN) {
        let Ok(lines) = read_tail_lines(&path) else {
            continue;
        };
        let dt: DateTime<Local> = DateTime::from(mtime);
        let observed = dt.format("%Y-%m-%dT%H:%M:%S%:z").to_string();

        for line in lines.into_iter().rev() {
            if !line.contains("rate_limits") {
                continue;
            }
            let Ok(obj) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let Some(found) = find_rate_limits(&obj) else {
                continue;
            };
            if let Some(mut bal) = parse_record(found, Some(observed.clone())) {
                bal.source = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(String::from);
                return bal;
            }
        }
    }

    QuotaBalance {
        ok: false,
        error: Some("No rate limit records found in local sessions".to_string()),
        ..Default::default()
    }
}

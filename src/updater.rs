//! Token-free update checker and SHA-256 verified downloader.
//!
//! Zero extra Cargo dependencies: uses Windows built-in `curl.exe` for HTTPS
//! (with optional runtime `GPT_KEEPGOING_GITHUB_TOKEN` passed strictly via stdin
//! `--config -`, never via CLI arguments, config files, or logs) and a pure
//! Rust FIPS 180-4 SHA-256 implementation.
//!
//! Supports two JSON formats:
//! 1. Static public `latest.json` manifest (recommended when source repo is private):
//!    `{ "version": "1.2.3", "notes": "...", "download_url": "https://...", "sha256": "...", "release_url": "https://..." }`
//! 2. GitHub Releases API JSON (`/repos/<owner>/<repo>/releases/latest`).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Ordering;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::config::default_app_dir;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_GITHUB_RELEASES_API: &str =
    "https://api.github.com/repos/HishamSanjag/chatgpt-keepgoing-rust/releases/latest";
pub const DEFAULT_RELEASES_PAGE: &str =
    "https://github.com/HishamSanjag/chatgpt-keepgoing-rust/releases";
pub const ENV_GITHUB_TOKEN: &str = "GPT_KEEPGOING_GITHUB_TOKEN";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub download_url: String,
    pub sha256: String,
    pub notes: String,
    pub source_kind: String,
    pub auth_required: bool,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DownloadUpdateResult {
    pub ok: bool,
    pub saved_path: String,
    pub sha256: String,
    pub verified: bool,
    pub error: String,
}

pub fn updates_dir() -> PathBuf {
    let dir = default_app_dir().join("updates");
    let _ = fs::create_dir_all(&dir);
    dir
}

/// Compare two semver-like strings (optional leading `v`, optional `-prerelease`).
/// Returns `current.cmp(latest)`.
pub fn compare_versions(current: &str, latest: &str) -> Ordering {
    let parse = |s: &str| -> (Vec<u64>, bool) {
        let trimmed = s.trim().trim_start_matches(['v', 'V']);
        let (core, has_pre) = match trimmed.split_once('-') {
            Some((c, _)) => (c, true),
            None => (trimmed, false),
        };
        let core = core.split('+').next().unwrap_or(core);
        let nums: Vec<u64> = core
            .split('.')
            .map(|p| p.trim().parse::<u64>().unwrap_or(0))
            .collect();
        (nums, has_pre)
    };

    let (a, a_pre) = parse(current);
    let (b, b_pre) = parse(latest);
    let max_len = a.len().max(b.len());
    for i in 0..max_len {
        let av = *a.get(i).unwrap_or(&0);
        let bv = *b.get(i).unwrap_or(&0);
        match av.cmp(&bv) {
            Ordering::Equal => continue,
            ord => return ord,
        }
    }
    // Stable release (has_pre = false) is newer than pre-release (has_pre = true)
    match (a_pre, b_pre) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

/// Standard FIPS 180-4 SHA-256 returning lowercase hex.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64) * 8;
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

/// Parse either a static `latest.json` manifest or a GitHub Releases API JSON payload.
pub fn parse_update_json(raw: &str, current_version: &str) -> Result<UpdateCheckResult, String> {
    let val: Value = serde_json::from_str(raw).map_err(|e| format!("Invalid update JSON: {e}"))?;
    let obj = val
        .as_object()
        .ok_or_else(|| "Update payload is not a JSON object".to_string())?;

    // Format 1: Static latest.json manifest
    if let Some(version) = obj.get("version").and_then(|v| v.as_str()) {
        let latest = version.trim().trim_start_matches(['v', 'V']).to_string();
        let update_available = compare_versions(current_version, &latest) == Ordering::Less;
        let download_url = obj
            .get("download_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let release_url = obj
            .get("release_url")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(DEFAULT_RELEASES_PAGE)
            .trim()
            .to_string();
        let sha256 = obj
            .get("sha256")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_lowercase();
        let notes = obj
            .get("notes")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        return Ok(UpdateCheckResult {
            current_version: current_version.trim_start_matches(['v', 'V']).to_string(),
            latest_version: latest,
            update_available,
            release_url,
            download_url,
            sha256,
            notes,
            source_kind: "manifest".to_string(),
            auth_required: false,
            error: String::new(),
        });
    }

    // Format 2: GitHub Releases API JSON
    if let Some(tag) = obj.get("tag_name").and_then(|v| v.as_str()) {
        let latest = tag.trim().trim_start_matches(['v', 'V']).to_string();
        let update_available = compare_versions(current_version, &latest) == Ordering::Less;
        let release_url = obj
            .get("html_url")
            .and_then(|v| v.as_str())
            .unwrap_or(DEFAULT_RELEASES_PAGE)
            .to_string();
        let notes = obj
            .get("body")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let mut download_url = String::new();
        let mut sha256 = String::new();
        if let Some(assets) = obj.get("assets").and_then(|v| v.as_array()) {
            for asset in assets {
                let name = asset
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_lowercase();
                if download_url.is_empty() && name.ends_with(".exe") {
                    if let Some(u) = asset
                        .get("browser_download_url")
                        .and_then(|v| v.as_str())
                        .or_else(|| asset.get("url").and_then(|v| v.as_str()))
                    {
                        download_url = u.to_string();
                    }
                }
                if sha256.is_empty() {
                    if let Some(digest) = asset.get("digest").and_then(|v| v.as_str()) {
                        if name.ends_with(".exe") {
                            sha256 = digest
                                .trim_start_matches("sha256:")
                                .trim()
                                .to_lowercase();
                        }
                    }
                }
            }
        }

        return Ok(UpdateCheckResult {
            current_version: current_version.trim_start_matches(['v', 'V']).to_string(),
            latest_version: latest,
            update_available,
            release_url,
            download_url,
            sha256,
            notes,
            source_kind: "github_release".to_string(),
            auth_required: false,
            error: String::new(),
        });
    }

    Err("Unrecognized update metadata format (expected `version` or `tag_name`)".to_string())
}

fn is_github_host(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("https://api.github.com/") || lower.starts_with("https://github.com/")
}

fn is_https_url(url: &str) -> bool {
    url.trim().to_ascii_lowercase().starts_with("https://")
}

fn optional_github_token(url: &str) -> Option<String> {
    if !is_github_host(url) {
        return None;
    }
    std::env::var(ENV_GITHUB_TOKEN)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn curl_binary() -> &'static str {
    if cfg!(windows) {
        "curl.exe"
    } else {
        "curl"
    }
}

fn fetch_url_text(url: &str) -> Result<(u16, String), String> {
    if !is_https_url(url) {
        return Err("Only HTTPS update URLs are allowed".to_string());
    }

    let mut cfg = String::new();
    cfg.push_str(&format!("url = \"{}\"\n", url.replace('"', "\\\"")));
    cfg.push_str("header = \"User-Agent: GPT-KeepGoing-Updater\"\n");
    if is_github_host(url) {
        cfg.push_str("header = \"Accept: application/vnd.github+json\"\n");
        cfg.push_str("header = \"X-GitHub-Api-Version: 2022-11-28\"\n");
    }
    if let Some(tok) = optional_github_token(url) {
        cfg.push_str(&format!(
            "header = \"Authorization: Bearer {}\"\n",
            tok.replace('"', "")
        ));
    }

    let mut child = Command::new(curl_binary())
        .args(["-sS", "-L", "--max-time", "15", "-w", "\n%{http_code}", "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to invoke {}: {e}", curl_binary()))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(cfg.as_bytes());
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("Update check failed: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "Network request failed".to_string()
        } else {
            err
        });
    }

    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let (body, code_str) = match text.rsplit_once('\n') {
        Some((b, c)) => (b.to_string(), c.trim().to_string()),
        None => (String::new(), text.trim().to_string()),
    };
    let status = code_str.parse::<u16>().unwrap_or(0);
    Ok((status, body))
}

/// Check for updates from either a configured static `latest.json` manifest URL
/// or the default GitHub Releases API endpoint.
pub fn check_for_updates(manifest_url: &str) -> UpdateCheckResult {
    let trimmed = manifest_url.trim();
    let target_url = if trimmed.is_empty() {
        DEFAULT_GITHUB_RELEASES_API
    } else {
        trimmed
    };

    let (status, body) = match fetch_url_text(target_url) {
        Ok(res) => res,
        Err(err) => {
            return UpdateCheckResult {
                current_version: APP_VERSION.to_string(),
                latest_version: String::new(),
                update_available: false,
                release_url: DEFAULT_RELEASES_PAGE.to_string(),
                download_url: String::new(),
                sha256: String::new(),
                notes: String::new(),
                source_kind: if trimmed.is_empty() {
                    "github_release".to_string()
                } else {
                    "manifest".to_string()
                },
                auth_required: false,
                error: err,
            };
        }
    };

    if matches!(status, 401 | 403 | 404) && is_github_host(target_url) && optional_github_token(target_url).is_none() {
        return UpdateCheckResult {
            current_version: APP_VERSION.to_string(),
            latest_version: String::new(),
            update_available: false,
            release_url: DEFAULT_RELEASES_PAGE.to_string(),
            download_url: String::new(),
            sha256: String::new(),
            notes: String::new(),
            source_kind: "github_release".to_string(),
            auth_required: true,
            error: "Private repository requires either a public latest.json feed URL or runtime GPT_KEEPGOING_GITHUB_TOKEN.".to_string(),
        };
    }

    if !(200..300).contains(&status) {
        return UpdateCheckResult {
            current_version: APP_VERSION.to_string(),
            latest_version: String::new(),
            update_available: false,
            release_url: DEFAULT_RELEASES_PAGE.to_string(),
            download_url: String::new(),
            sha256: String::new(),
            notes: String::new(),
            source_kind: if trimmed.is_empty() {
                "github_release".to_string()
            } else {
                "manifest".to_string()
            },
            auth_required: status == 401 || status == 403,
            error: format!("Update server returned HTTP {status}"),
        };
    }

    match parse_update_json(&body, APP_VERSION) {
        Ok(parsed) => parsed,
        Err(err) => UpdateCheckResult {
            current_version: APP_VERSION.to_string(),
            latest_version: String::new(),
            update_available: false,
            release_url: DEFAULT_RELEASES_PAGE.to_string(),
            download_url: String::new(),
            sha256: String::new(),
            notes: String::new(),
            source_kind: "unknown".to_string(),
            auth_required: false,
            error: err,
        },
    }
}

fn sanitize_filename(url: &str) -> String {
    let raw = url
        .split('?')
        .next()
        .unwrap_or(url)
        .rsplit('/')
        .next()
        .unwrap_or("gpt-keepgoing-update.exe");
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if clean.is_empty() {
        "gpt-keepgoing-update.exe".to_string()
    } else {
        clean
    }
}

fn download_file(url: &str, dest: &Path) -> Result<u16, String> {
    if !is_https_url(url) {
        return Err("Only HTTPS download URLs are allowed".to_string());
    }

    let mut cfg = String::new();
    cfg.push_str(&format!("url = \"{}\"\n", url.replace('"', "\\\"")));
    cfg.push_str("header = \"User-Agent: GPT-KeepGoing-Updater\"\n");
    if is_github_host(url) && url.contains("/releases/assets/") {
        cfg.push_str("header = \"Accept: application/octet-stream\"\n");
    }
    if let Some(tok) = optional_github_token(url) {
        cfg.push_str(&format!(
            "header = \"Authorization: Bearer {}\"\n",
            tok.replace('"', "")
        ));
    }

    let dest_str = dest.to_string_lossy().to_string();
    let mut child = Command::new(curl_binary())
        .args([
            "-sS",
            "-L",
            "--max-time",
            "120",
            "-o",
            &dest_str,
            "-w",
            "%{http_code}",
            "--config",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to invoke {}: {e}", curl_binary()))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(cfg.as_bytes());
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("Download failed: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "Download request failed".to_string()
        } else {
            err
        });
    }

    let status = String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<u16>()
        .unwrap_or(0);
    Ok(status)
}

/// Download an update asset to `%LOCALAPPDATA%\AutoResume\updates\` and verify SHA-256
/// if provided. Deletes the downloaded file on checksum mismatch. Never auto-executes.
pub fn download_and_verify_update(download_url: &str, expected_sha256: &str) -> DownloadUpdateResult {
    let dir = updates_dir();
    let fname = sanitize_filename(download_url);
    let dest = dir.join(fname);

    let status = match download_file(download_url, &dest) {
        Ok(s) => s,
        Err(err) => {
            let _ = fs::remove_file(&dest);
            return DownloadUpdateResult {
                ok: false,
                saved_path: String::new(),
                sha256: String::new(),
                verified: false,
                error: err,
            };
        }
    };

    if !(200..300).contains(&status) {
        let _ = fs::remove_file(&dest);
        return DownloadUpdateResult {
            ok: false,
            saved_path: String::new(),
            sha256: String::new(),
            verified: false,
            error: format!("Download returned HTTP {status}"),
        };
    }

    let bytes = match fs::read(&dest) {
        Ok(b) => b,
        Err(err) => {
            return DownloadUpdateResult {
                ok: false,
                saved_path: String::new(),
                sha256: String::new(),
                verified: false,
                error: format!("Failed to read downloaded file: {err}"),
            };
        }
    };

    let actual_sha = sha256_hex(&bytes);
    let expected = expected_sha256.trim().to_lowercase();
    if !expected.is_empty() && actual_sha != expected {
        let _ = fs::remove_file(&dest);
        return DownloadUpdateResult {
            ok: false,
            saved_path: String::new(),
            sha256: actual_sha,
            verified: false,
            error: "SHA-256 checksum mismatch; downloaded file was deleted.".to_string(),
        };
    }

    DownloadUpdateResult {
        ok: true,
        saved_path: dest.to_string_lossy().to_string(),
        sha256: actual_sha,
        verified: !expected.is_empty(),
        error: String::new(),
    }
}

/// Validate that a staged update executable exists, has a `.exe` extension,
/// and resides strictly inside `updates_dir()` (prevents path traversal).
pub fn validate_staged_update_path(path: &Path) -> Result<PathBuf, String> {
    validate_staged_update_path_in(path, &updates_dir())
}

pub fn validate_staged_update_path_in(path: &Path, allowed_dir: &Path) -> Result<PathBuf, String> {
    let ext_ok = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("exe"))
        .unwrap_or(false);
    if !ext_ok {
        return Err("Staged update must be a .exe file.".to_string());
    }
    let canon_file = fs::canonicalize(path)
        .map_err(|_| "Staged update file does not exist.".to_string())?;
    let canon_dir = fs::canonicalize(allowed_dir)
        .map_err(|_| "Updates directory is inaccessible.".to_string())?;
    if !canon_file.starts_with(&canon_dir) || !canon_file.is_file() {
        return Err("Staged update must reside strictly inside the updates directory.".to_string());
    }
    Ok(canon_file)
}

/// Build the detached Windows `.cmd` helper script that waits for `pid` to exit,
/// backs up `target_exe`, replaces it with `staged_exe` (rolling back on error),
/// launches the updated executable, and cleans up temporary files and itself.
pub fn build_apply_script(pid: u32, staged_exe: &Path, target_exe: &Path) -> String {
    let staged = staged_exe.to_string_lossy();
    let target = target_exe.to_string_lossy();
    let bak = format!("{target}.bak");
    let lines = [
        "@echo off",
        "setlocal",
        &format!("set \"PID={pid}\""),
        &format!("set \"STAGED={staged}\""),
        &format!("set \"TARGET={target}\""),
        &format!("set \"BACKUP={bak}\""),
        "set /a TRIES=0",
        ":wait_loop",
        "tasklist /FI \"PID eq %PID%\" 2>NUL | find /I \"%PID%\" >NUL",
        "if errorlevel 1 goto do_swap",
        "set /a TRIES+=1",
        "if %TRIES% GEQ 30 goto do_swap",
        "timeout /t 1 /nobreak >NUL",
        "goto wait_loop",
        ":do_swap",
        "if exist \"%BACKUP%\" del /f /q \"%BACKUP%\" >NUL 2>&1",
        "copy /y \"%TARGET%\" \"%BACKUP%\" >NUL 2>&1",
        "copy /y \"%STAGED%\" \"%TARGET%\" >NUL 2>&1",
        "if errorlevel 1 goto rollback",
        "del /f /q \"%BACKUP%\" >NUL 2>&1",
        "del /f /q \"%STAGED%\" >NUL 2>&1",
        "start \"\" \"%TARGET%\"",
        "goto cleanup",
        ":rollback",
        "if exist \"%BACKUP%\" copy /y \"%BACKUP%\" \"%TARGET%\" >NUL 2>&1",
        "if exist \"%BACKUP%\" del /f /q \"%BACKUP%\" >NUL 2>&1",
        "start \"\" \"%TARGET%\"",
        ":cleanup",
        "del /f /q \"%~f0\" >NUL 2>&1",
    ];
    format!("{}\r\n", lines.join("\r\n"))
}

/// Validate the staged update `.exe`, write `apply_update.cmd` into `updates_dir()`,
/// and spawn it detached with `CREATE_NO_WINDOW`. The caller must exit right after.
#[cfg(windows)]
pub fn spawn_apply_and_restart(staged_path: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let staged = validate_staged_update_path(Path::new(staged_path))?;
    let target = std::env::current_exe()
        .map_err(|e| format!("Failed to locate current executable: {e}"))?;
    let pid = std::process::id();

    let script = build_apply_script(pid, &staged, &target);
    let script_path = updates_dir().join("apply_update.cmd");
    fs::write(&script_path, script.as_bytes())
        .map_err(|e| format!("Failed to write update helper script: {e}"))?;

    Command::new("cmd.exe")
        .args(["/C", &script_path.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to launch update helper: {e}"))?;

    Ok(())
}

#[cfg(not(windows))]
pub fn spawn_apply_and_restart(_staged_path: &str) -> Result<(), String> {
    Err("One-click update installation is only supported on Windows.".to_string())
}

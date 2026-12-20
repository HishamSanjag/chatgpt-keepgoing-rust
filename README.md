# GPT KeepGoing (Rust)

**Auto-continue desktop assistant for the ChatGPT Windows desktop app — rebuilt in Rust + Tauri v2 with a modern UI and reliable detection for ChatGPT `26.1215+`.**

---

## Overview

When a long task in the ChatGPT Windows desktop app pauses because you hit the 5-hour usage limit, the client does not automatically refresh its quota banner in the background and does not resume the task on its own.

**GPT KeepGoing** runs quietly in the Windows system tray, monitors your selected conversation via Windows UI Automation, waits for the reset time, forces a UI refresh if the banner lags, and automatically clicks **Resume goal** (if the conversation has a goal) or sends a localized continuation prompt (if it does not).

It never touches your account credentials, never calls network APIs, and never modifies the ChatGPT client.

---

## Key Improvements Over the Python Reference

| Area | Reference (`GPT_KeepGoing-main`) | Rust Desktop App (`gpt-keepgoing`) |
| --- | --- | --- |
| **UI & Runtime** | `tkinter` (~37 MB PyInstaller bundle) | Modern dark-mode **Tauri v2 + Windows WebView2** UI, single native Rust binary, zero Node/Python required |
| **UIA Depth Limit** | Capped at depth `34` (cut off depth 35 quota subtext, `ProseMirror` composer, and `Send` button in ChatGPT `26.1215.x`) | Raised to depth `64` / `8000` nodes with selective COM property reads |
| **Quota Detection** | Missed English `"You’re out of usage until 12:51 PM"` and `"until usage resets"` (misread as `Idle`) | Recognizes English & Chinese quota banners, 12-hour `AM/PM`, 24-hour, ISO, CJK, and English dates; scopes `StatusBarControl` so chat messages discussing limits never cause false positives |
| **Sidebar Discovery** | Only matched Chinese `ListControl` ending in `"中的已安排任务"` | Discovers **Projects** (`Chats in <project>` + legacy Chinese), **Pinned**, and **Recents** sections, and infers the open thread's project automatically |
| **Local Quota Parsing** | Only scanned `YYYY/MM/DD` folders from the last 3 calendar days | Recursively scans `~/.codex/sessions/**/*.jsonl` sorted by file modification time so long-lived sessions updated today are always found |
| **Multi-language** | 7 languages (ZH, EN, JA, KO, DE, FR, IT) | Full 7-language UI + localized continuation prompts + English & Chinese ChatGPT UIA labels |

---

## Features

- **Automatic client discovery** via Win32 `CreateToolhelp32Snapshot` + `EnumWindows` (no window title configuration needed).
- **Live dashboard** showing status, scheduler phase, goal mode, live `HH:MM:SS` reset countdown, 5-hour & weekly quota bars, and the last 20 log lines.
- **Target conversation selector** grouped by **Projects**, **Pinned**, and **Recents**, plus **Use current** and **Follow open conversation** modes.
- **Goal-first continuation**: clicks **Resume goal** (and confirms follow-up dialogs) when a goal is paused/stalled by quota; otherwise pastes and sends the localized continuation prompt (never overwrites an unsent composer draft).
- **Human-in-the-loop safety**: never approves permission prompts and never replies when ChatGPT is waiting for your input — sends a Windows tray notification instead.
- **System tray & autostart**: closing the window minimizes to the tray (`Show Dashboard`, `Continue Now`, `Quit`), with optional `HKCU\...\Run` Windows startup.
- **Persistent config & daily logs**: stored in `%LOCALAPPDATA%\AutoResume\config.json` and `%LOCALAPPDATA%\AutoResume\logs\YYYY-MM-DD.jsonl` (30-day retention).

---

## Requirements

- **Windows 10 or 11** (WebView2 Runtime is built into Windows 11 and standard on Windows 10).
- **ChatGPT Windows desktop app** (`OpenAI.Codex`, tested live against `26.1215.5372.0`).
- **Rust toolchain** (`rustc` / `cargo`, tested with `1.99.1`) to build from source. No Node.js, npm, or Python is required.

---

## Building & Running

### Run in development

```powershell
cargo run
```

### Build release executable

```powershell
cargo build --release
```

The standalone executable is written to:

```text
target\release\gpt-keepgoing.exe
```

### Run tests

1. **Unit & state-machine tests** (16 cases, no live ChatGPT window required):

```powershell
cargo test --test core_tests -- --nocapture
```

2. **Live ChatGPT UI Automation verification** (requires the ChatGPT desktop app to be open):

```powershell
cargo test --test live_chatgpt_test -- --ignored --nocapture
```

---

## Architecture

```text
src/
├── main.rs        # Single-instance mutex, Tauri v2 app, tray icon, IPC commands
├── lib.rs         # Library exports
├── constants.rs   # Multi-language UIA labels (EN + ZH), state/phase/goal codes
├── config.rs      # %LOCALAPPDATA%\AutoResume\config.json persistence
├── i18n.rs        # 7-language strings and localized continuation prompts
├── logbook.rs     # Daily JSONL log writer with retention pruning
├── discovery.rs   # Win32 process/window discovery and foreground activation
├── reader.rs      # Windows UIA tree walker (depth 64) + pure snapshot/reset-time parser
├── sidebar.rs     # ChatGPT 26.1215+ sidebar parser (Projects, Pinned, Recents)
├── ratelimit.rs   # Read-only ~/.codex/sessions/**/*.jsonl quota parser
├── planner.rs     # Pure decision & state-classification functions
├── actor.rs       # Thread switching, L1/L2 refresh ladder, goal resume, clipboard send
├── engine.rs      # Background scheduler thread + state machine
├── autostart.rs   # HKCU\Software\Microsoft\Windows\CurrentVersion\Run toggle
├── notify.rs      # Shell_NotifyIconW balloon notifications + FlashWindow fallback
└── updater.rs     # Token-free update checker & SHA-256 verified downloader
ui/
├── index.html     # 2-column dashboard markup & confirmation modal
├── styles.css     # Matte charcoal native UI with fluid full-window scaling
└── app.js         # Tauri IPC bindings, live countdown, 7-language UI switcher
.github/workflows/
├── ci.yml         # Windows CI (unit tests + release build on push/PR)
└── release.yml    # Tagged release packaging, SHA256SUMS.txt & latest.json
```

---

## Updates, Private Repo & Public Distribution

GPT KeepGoing includes a built-in update system (`src/updater.rs`) with **zero embedded tokens or credentials**:

- Uses Windows built-in `curl.exe` over HTTPS (no extra Cargo dependencies).
- Supports both:
  1. A **public static `latest.json` manifest** (`version`, `download_url`, `sha256`, `release_url`, `notes`) configured in Settings.
  2. **GitHub Releases API** (`https://api.github.com/repos/HishamSanjag/chatgpt-keepgoing-rust/releases/latest`).
- Verifies downloaded binaries against `SHA-256` (deletes the file automatically on mismatch) and saves them to `%LOCALAPPDATA%\AutoResume\updates\` without silent execution.
- Optional private-repo access during testing uses the runtime environment variable `GPT_KEEPGOING_GITHUB_TOKEN` passed via stdin (`curl.exe --config -`) — never stored on disk, never placed in command-line arguments, and never embedded in the executable.

### Private Repository vs. Open-Source Distribution

Because `https://github.com/HishamSanjag/chatgpt-keepgoing-rust` is currently **private**, unauthenticated users cannot download releases or check the GitHub Releases API directly (`404`/`401`/`403`). You should **never** embed a GitHub Personal Access Token inside a distributed binary, because anyone can extract it.

Three safe options:

1. **Make the repo public** (simplest if the project is open source for everyone): GitHub Releases and `latest.json` become directly accessible to every user with zero tokens.
2. **Keep source private + publish a public releases-only mirror**: Create a separate public repo or Cloudflare R2 / GitHub Pages bucket hosting only the compiled `.exe`, `.zip`, `SHA256SUMS.txt`, and `latest.json`, and point the app's update feed URL there.
3. **Private-only collaborators**: Keep the repo private and let collaborators authenticate locally using `GPT_KEEPGOING_GITHUB_TOKEN`.

### CI/CD & Creating a Release

- **CI** (`.github/workflows/ci.yml`): Runs `cargo test --test core_tests` and `cargo build --release` on `windows-latest` for every push and PR to `main`.
- **Release** (`.github/workflows/release.yml`): Push a version tag (e.g. `git tag v1.0.1 && git push origin v1.0.1`) or run via `workflow_dispatch`. The workflow tests, builds, packages `.exe` + `.zip`, generates `SHA256SUMS.txt` and `latest.json`, and publishes the GitHub Release using GitHub's built-in `GITHUB_TOKEN`.

---

## Honest Limitations

- **Client UI wording dependency**: Detection relies on Windows UI Automation accessibility names and classes (`ProseMirror`, `StatusBarControl`, `Chats in <project>`, `"You’re out of usage until ..."`). Future ChatGPT desktop updates that rename controls or change DOM nesting may require updating `src/constants.rs`, `src/reader.rs`, or `src/sidebar.rs`.
- **Foreground interruption at reset time**: Because the ChatGPT desktop client does not refresh quota state in the background, forcing a refresh (L1 switch to New chat and back, or L2 `Ctrl+R`) must bring the ChatGPT window to the foreground briefly.
- **Collapsed sidebar**: If the ChatGPT sidebar is hidden/collapsed, sidebar conversations cannot be enumerated until the sidebar is visible.
- **Local quota percentages are not live**: Percentage bars come from local `~/.codex/sessions/**/*.jsonl` rollout records written when a turn completes. When the recorded 5-hour window does not match the live banner's reset time, GPT KeepGoing displays **"percentage pending"** rather than a stale number.
- **One target conversation at a time**: Monitoring multiple conversations simultaneously would require switching threads every minute.
- **Elevation parity**: If ChatGPT runs as Administrator, GPT KeepGoing must also run elevated for Windows UI Automation and focus calls to succeed.
- **Not affiliated with OpenAI**: Third-party desktop automation utility.

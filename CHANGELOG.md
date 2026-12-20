# Changelog

All notable changes to **GPT KeepGoing** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-20

### Added
- Native Windows desktop application built with Rust and Tauri v2 (WebView2), zero Node/Python runtime required.
- Multi-conversation monitoring with per-conversation status tracking (`Running`, `Paused`, `Completed`, `Blocked`, `Quota exhausted`, `Waiting for permission`, `Waiting for your reply`, `Idle`, `Pending`, `Not found`).
- Round-robin scheduler that avoids unnecessary switching during account-wide quota waits and disables only completed/blocked conversations while continuing the rest.
- Modern 2-column matte charcoal UI (Settings on the left, Followed Conversations & Activity Log on the right) with fluid full-window scaling and native dark Windows title bar.
- Reliable ChatGPT `26.1215+` Windows UI Automation detection:
  - Raised depth cap to `64` / `8000` nodes to reach depth-35 banners, `ProseMirror` composer, and `Send` button.
  - English & Chinese quota banner detection including 12-hour `AM/PM`, 24-hour, ISO, CJK, and English date reset timestamps.
  - Sidebar conversation discovery across **Projects**, **Pinned**, and **Recents**.
  - Read-only local `~/.codex/sessions/**/*.jsonl` quota balance parsing sorted by modification time.
- 7-language UI and localized continuation prompts (`en`, `zh-CN`, `ja`, `ko`, `de`, `fr`, `it`).
- Token-free secure update system supporting static public `latest.json` manifests and GitHub Releases API, with pure Rust FIPS 180-4 SHA-256 verification and one-click **Install & restart** (with automatic backup and rollback).
- GitHub Actions CI (`ci.yml`) and Release (`release.yml`) workflows for Windows x64 builds, checksums, and `latest.json` manifest generation.
- System tray integration, single-instance mutex, `HKCU\...\Run` autostart toggle, tray balloon notifications, and daily JSONL logs.

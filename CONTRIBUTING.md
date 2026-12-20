# Contributing to GPT KeepGoing

Thanks for contributing! Here is everything you need to get started.

## Development Setup

- **OS**: Windows 10 or 11 (WebView2 Runtime required).
- **Toolchain**: Rust stable (`rustc` / `cargo`). No Node.js, npm, or Python is required.
- **ChatGPT Desktop App**: Optional for unit tests, required for live UIA verification.

## Common Commands

```powershell
# Run unit & state-machine tests (no live ChatGPT window needed)
cargo test --test core_tests -- --nocapture

# Check binary compilation quickly
cargo check --bins

# Run live ChatGPT UIA verification (requires ChatGPT desktop app open)
cargo test --test live_chatgpt_test -- --ignored --nocapture

# Build release executable
cargo build --release
```

## Pull Request Guidelines

- Keep changes focused and add/update unit tests in `tests/core_tests.rs` when touching logic in `src/`.
- Ensure `cargo test --test core_tests` and `cargo check --bins` pass with **zero warnings**.
- Use synthetic conversation/project names in tests and documentation.
- **Never commit secrets, tokens, personal logs, `config.json`, or real ChatGPT UI tree dumps.**
- Do not embed GitHub tokens or credentials into the binary or update system.

## Releasing a New Version

1. Update `version` in `Cargo.toml` and `tauri.conf.json`, and update `CHANGELOG.md`.
2. Commit and push to `main`.
3. Create and push an annotated tag:
   ```powershell
   git tag -a v0.2.0 -m "GPT KeepGoing v0.2.0"
   git push origin v0.2.0
   ```
4. Hyphenated tags (e.g. `v0.2.0-beta.1`) are automatically marked as GitHub **pre-releases**.

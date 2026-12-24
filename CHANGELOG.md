# Changelog

All notable changes to **Wavr** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0] - 2026-12-24

### Added
- **In-App AI Agents workspace** — register CLI agents (`Claude Code`, `Agy`, `OMP`, `Cursor`, `Pi`, `Codex`, or custom commands), send PRs directly from the PR Actions bar, run isolated parallel per-PR threads, stream Markdown/Raw reviews, retry failed turns, and discuss reviews interactively across multiple turns.
- **Model override selector** — optionally override each agent's default model per PR review, mid-discussion, or in Settings (with per-CLI presets and custom model IDs).
- **Auto-refresh PR list** — configurable background auto-refresh (`Off`, `30s`, `60s`, `2m`, `5m`) via Settings or 1-click toggle pill in the PR list header.
- **Native macOS notifications with Wavr logo & click-to-open** — uses `UNUserNotificationCenter` inside `Wavr.app` so notifications display the Wavr app icon and clicking a notification brings Wavr to the front and opens that exact PR.
- **Starred Repositories** section in the sidebar with fuzzy search so pinned repos stay visible even with 0 open PRs.

### Changed
- Replaced giant dismissible copy banners with compact 2-second inline `"Copied"` button feedback.
- Auto-inject non-interactive flags (`-p` / `exec`) for bare CLI agent commands and route `stderr` / Claude permission warnings cleanly to collapsible per-turn logs.
- Updated CI actions (`checkout@v7`, `upload-artifact@v7`, `download-artifact@v8`, `action-gh-release@v3`) and upgraded `toml` to `1.2`.

## [0.1.0] - 2026-12-22

### Added
- Native Rust desktop GUI (`iced` 0.14) for browsing, watching, and reviewing GitHub Pull Requests.
- Multi-server support (`github.com`, GitHub Enterprise Server, and custom local GraphQL endpoints) with per-server authentication (`env`, `gh auth token`, and OS Keychain).
- Saved **Sessions** (`user + server`) with top-bar switcher and `Cmd/Ctrl + [` / `]` cycling.
- **Need Review** queue with fuzzy repository search across accessible repos, background polling (`30s`–`5m`), automatic exclusion of own PRs, and native macOS notifications on newly opened PRs.
- In-app PR viewer with rendered markdown descriptions, reviews, comments, failure-sorted CI checks, and expandable line-numbered unified file diffs.
- Direct PR actions: **Approve**, **Merge** (`Squash` / `Merge` / `Rebase` with confirmation), **Close / Reopen**, and **Draft ↔ Ready**.
- **Themes & Config** view with 6 live palettes (*Midnight Dark*, *Tokyo Night*, *Catppuccin Mocha*, *Nord*, *Gruvbox Dark*, *GitHub Light*) and persisted preferences.
- Multi-platform CI and tag-driven GitHub Releases (`macOS arm64/x86_64`, `Linux x86_64`, `Windows x86_64`).

# Changelog

All notable changes to **Wavr** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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

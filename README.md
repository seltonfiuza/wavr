<div align="center">
  <img src="assets/wavr-icon.png" alt="Wavr Icon" width="112" />
  <h1>Wavr</h1>
  <p><strong>Native Rust GitHub Pull Request watcher and reviewer.</strong></p>
  <p>
    <a href="https://github.com/seltonfiuza/wavr/actions/workflows/ci.yml">
      <img src="https://github.com/seltonfiuza/wavr/actions/workflows/ci.yml/badge.svg" alt="CI" />
    </a>
    <a href="https://github.com/seltonfiuza/wavr/releases">
      <img src="https://img.shields.io/github/v/release/seltonfiuza/wavr" alt="Release" />
    </a>
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT" />
    </a>
  </p>
</div>

---

**Wavr** (`watcher + reviewer`) is a fast, native desktop GUI built with Rust and [`iced`](https://iced.rs) for monitoring GitHub repositories, triaging incoming Pull Requests, reading syntax-highlighted descriptions and unified file diffs, and approving or merging without leaving the app.

## Features

- **Need Review Queue & macOS Alerts** — Watch repositories (fuzzy-searchable from your accessible GitHub repos or pasted by `owner/repo` / URL) and receive native macOS Notification Center alerts when teammates open new PRs. Your own PRs are automatically excluded.
- **Sessions (User + Server)** — Save and switch between `(username + GitHub server)` sessions with one click or `Cmd+[` / `Cmd+]`. Works with **GitHub.com**, **GitHub Enterprise Server**, and local GraphQL endpoints.
- **In-App PR Viewer & Diff Inspector** — Inspect PR markdown descriptions, reviews, comments, failure-sorted CI checks, and expandable line-numbered color-coded unified diffs directly inside the app.
- **PR Actions** — **Approve**, **Merge** (`Squash` / `Merge` / `Rebase` with confirmation), **Close / Reopen**, and **Draft ↔ Ready** transitions right from the right-aligned PR Actions bar.
- **6 Live Themes & Persistent Config** — Switch live between *Midnight Dark*, *Tokyo Night*, *Catppuccin Mocha*, *Nord*, *Gruvbox Dark*, and *GitHub Light*, plus configurable default merge method and watch poll interval (`30s`–`5m`).

## Installation

### macOS (Prebuilt Release)

Download the latest `.dmg` or `.zip` for Apple Silicon (`arm64`) or Intel (`x86_64`) from the [Releases page](https://github.com/seltonfiuza/wavr/releases), drag **Wavr.app** into `/Applications`, and launch.

> **Note:** Prebuilt macOS bundles are currently ad-hoc signed. If macOS Gatekeeper blocks the first launch, right-click `Wavr.app` → **Open**, or run:
> ```bash
> xattr -dr com.apple.quarantine /Applications/Wavr.app
> ```

### Build & Install from Source (macOS)

Requires Rust 1.85+ (`rustup`).

```bash
git clone https://github.com/seltonfiuza/wavr.git
cd wavr
./scripts/bundle-macos.sh --install
open /Applications/Wavr.app
```

### Build from Source (Linux / Windows)

```bash
# Ubuntu / Debian system deps
sudo apt-get install -y pkg-config libdbus-1-dev libxkbcommon-dev libwayland-dev \
  libx11-dev libxcursor-dev libxi-dev libxrandr-dev libfontconfig1-dev libexpat1-dev

cargo build --release --locked
./target/release/wavr
```

## Authentication

Wavr resolves GitHub tokens automatically per server in this order:

1. **Environment variables** — `GITHUB_TOKEN` / `GH_TOKEN` (for `github.com`), or `GH_ENTERPRISE_TOKEN` (for Enterprise servers)
2. **GitHub CLI** — `gh auth token --hostname <host>` (zero-config if you already use `gh`)
3. **OS Keychain** — Tokens entered in Wavr's Auth panel can be stored securely in macOS Keychain, Linux Secret Service, or Windows Credential Manager (never written to `config.toml`)

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Cmd/Ctrl + F` or `/` | Focus PR filter search |
| `Cmd/Ctrl + L` | Focus username input |
| `Cmd/Ctrl + R` | Refresh PRs / check watched repos |
| `Cmd/Ctrl + B` | Toggle left sidebar |
| `Cmd/Ctrl + [` / `]` | Cycle saved sessions |
| `Cmd/Ctrl + ,` | Open Themes & Config |
| `j` / `k` or `↓` / `↑` | Navigate PR list |
| `Enter` | Open highlighted PR |
| `1` / `2` / `3` | Switch Overview / Checks / Files tabs |
| `e` | Toggle Split / Expanded PR view |
| `Esc` | Cancel confirmation / close panel or PR |

## Creating a Release

Tagging a version automatically triggers [`.github/workflows/release.yml`](.github/workflows/release.yml), which verifies tests, builds macOS (`arm64` & `x86_64` `.dmg` + `.zip`), Linux (`x86_64` `.tar.gz`), and Windows (`x86_64` `.zip`) artifacts, generates `SHA256SUMS.txt`, and publishes a GitHub Release:

```bash
# 1. Bump `version` in Cargo.toml and update CHANGELOG.md
# 2. Commit, tag matching Cargo.toml version, and push
git tag v0.1.0
git push origin main --tags
```

## License

MIT — see [LICENSE](LICENSE).

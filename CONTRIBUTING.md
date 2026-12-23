# Contributing to Wavr

Thanks for your interest in contributing to **Wavr**!

## Development Setup

- Install Rust 1.85+ via [rustup](https://rustup.rs).
- On Linux, install the GUI and keyring development libraries:
  ```bash
  sudo apt-get install -y pkg-config libdbus-1-dev libxkbcommon-dev libwayland-dev \
    libx11-dev libxcursor-dev libxi-dev libxrandr-dev libfontconfig1-dev libexpat1-dev
  ```

## Running Locally

```bash
cargo run
```

To enable debug logs:

```bash
RUST_LOG=wavr=debug cargo run
```

## Before Opening a Pull Request

Please make sure all checks pass locally (these exact commands run in CI):

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
```

Keep domain/API logic (`src/domain/`, `src/github/`) decoupled from `iced` UI views (`src/ui/`) so business logic stays unit-testable without a GUI window.

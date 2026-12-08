<p align="center">
<img src="https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white" alt="Rust">
<img src="https://img.shields.io/badge/egui-000000?style=for-the-badge&logo=rust&logoColor=white" alt="egui">
<a href="https://github.com/pavelc4/oxide/releases"><img src="https://img.shields.io/github/v/release/pavelc4/oxide?label=Release&style=for-the-badge&logo=github&logoColor=white&labelColor=222" alt="Latest Release"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/GPLv3-white?style=for-the-badge&logo=gnu&logoColor=white&label=License&labelColor=222" alt="License"></a>
</p>

## About Oxide
Oxide is a native Rust desktop app for inspecting and managing Android devices over ADB. The desktop UI uses egui and does not require a webview.

## Features
- **Device Management**: discover ADB devices, inspect device information, and view performance snapshots
- **App Manager**: list, install, export, and manage packages
- **File Explorer**: browse, upload, download, rename, and delete device files
- **Wireless ADB**: connect, disconnect, and enable TCP/IP mode
- **Process Manager**: inspect processes and request confirmed termination
- **Shell and Logcat**: run shell commands and poll/filter a bounded log snapshot
- **Fastboot**: discover devices, read variables, and inspect a local ROM plan. Flash, erase, sideload, and OEM writes are not available.
- **Audit Log**: optional local JSONL history of operation outcomes

## Build and run

The native Rust package is the application entry point. No Bun, Vite, Tauri, or WebView is needed to build or run it.

```sh
cargo run --locked
```

Build a release binary with:

```sh
cargo build --release --locked
```

Oxide connects to the local ADB server at `127.0.0.1:5037`; start it separately with `adb start-server` when needed.

## Tests

Unit tests are stored under `tests/unit/`. Public integration contracts are in `tests/contracts.rs`.

```sh
cargo test --locked --tests
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
```

Oxide is fully native: there is no Svelte, Tauri, WebView, Bun, or Node.js source in the repository. The original device artwork, shape references, and icon assets are preserved under `assets/`; the executable embeds the icons from there. UI verification notes live in `doc/`.

## Supported Platforms
- Linux: native build verified
- macOS and Windows: not verified yet

## Resources
- [Releases](https://github.com/pavelc4/oxide/releases)
- [Changelog](CHANGELOG.md)
- [Issues](https://github.com/pavelc4/oxide/issues)

## License
Oxide is open-sourced software licensed under the [GNU General Public License v3.0](LICENSE).

# Native egui migration

Migrate the desktop application to pure Rust with egui/eframe. Preserve the
existing layout, navigation, appearance, workflows, and original assets. The
web stack has been removed; the native application is the only source tree.

## Commit rules

- Make one logical, independently testable change per commit. Include its tests
  and checklist updates in the same commit.
- Unit tests must pass before every commit. Record the actual command/result in
  the commit body; do not commit a failing or untested step.
- Use a descriptive `type(scope): summary` header, an explanation, and trailers:

  ```text
  Signed-off-by: pavelc4 <pavelc4@users.noreply.github.com>
  Assisted-by: LLM
  ```

- Never push. `AGENTS.md` is intentionally local: never stage or force-add it.
- Do not delete or overwrite existing assets, including `assets/device.svg`,
  `assets/icons/`, and the existing shape references. Removing the old
  runtime does not authorize removing its assets.

## Architecture

- One Rust package in the repository root, not a multi-crate workspace. Its
  application source lives under `src/`, assets under `assets/`, tests under
  `tests/`, and UI verification notes under `doc/`.
- `app.rs` owns application state and navigation; `ui/` renders it and produces
  typed commands. Page-specific filters, selection, and scroll state live with
  their pages.
- `jobs.rs` executes device/file work away from the UI thread and delivers typed
  results. Track the request and device so stale results cannot replace a new
  selection. Do not submit work on every repaint or block discovery behind a
  long transfer.
- Reuse `device/`, `fastboot/`, `core/`, `audit/`, and `setup/` logic without a
  dependency on Tauri or JavaScript.
- Keep native unit tests in `tests/unit/` and public contract tests in
  `tests/`; source files should only point to their test modules.
- Keep saved Rust configuration compatible. Browser `localStorage` preferences
  need explicit native equivalents; importing old WebView storage is not
  automatic.
- Do not turn demo output into production device data or silently expand scope
  to unfinished legacy operations.

## Implementation checklist

### Baseline and reusable backend

- [x] Run the existing Rust unit suite with isolated data/temp directories.
- [x] Create the native package and preserve existing backend unit coverage.
- [x] Make native tests independent of a running GUI, ADB server, USB device,
      and the user's configuration.
- [x] Preserve every tracked asset; compare the asset list/content at cutover.

### Native runtime and application shell

- [x] Add the native window, shutdown handling, and embedded application icon.
- [ ] Add typed background commands/results, bounded work, stale-result
      rejection, and polling that does not duplicate work per frame.
- [x] Port theme colors, typography, corner styles, and shared controls.
- [x] Restyle the native UI with the ink/paper editorial palette, thin card
      outlines, and neutral accent presets.
- [x] Keep the original navigation destinations and persist page
      state across navigation.
- [x] Display the original device SVG through a native image loader.
- [ ] Cover navigation and loading/empty/error states with headless UI tests.

### Screens (one logical screen/workflow per commit)

- [x] Devices: discovery, selection, information, performance, wireless ADB.
- [x] Apps: filters/search, details, install/export, single/batch actions.
- [x] Files: navigation, selection/details, transfer, create/rename/delete.
- [x] Process: refresh/filter, details, and supported process actions.
- [x] Shell: command execution, history, clear/copy output.
- [x] Logcat: refresh/pause, filters/search, clear and export.
- [x] Audit: opt-in operation history, filtering and explicit clearing.
- [x] Settings: native persistence, theme/appearance and supported preferences.
- [x] Flasher: reproduce the page and distinguish supported backend operations
      from previously unwired features; never simulate a successful flash.

### Cutover and verification

- [x] Run formatting, Clippy, and the complete native test suite.
- [x] Build and launch the native executable without Tauri, Bun, or a dev server.
- [ ] Compare screens with the existing UI at narrow and wide desktop sizes.
- [ ] Exercise keyboard navigation, both themes, dialogs, disconnects, errors,
      and non-destructive controls. Record what requires real hardware.
- [x] Make native run/test/build commands primary in the README.
- [ ] Review staged files: no `AGENTS.md`, no deleted/overwritten assets, no
      unrelated changes. Commit locally only after unit tests pass.

### Test and module cleanup

- [x] Move unit-test implementations to `tests/unit/` while retaining
      private access through test-only child modules.
- [x] Split worker command execution and File Explorer detail controls out of
      their large source files.
- [x] Keep each native Rust source file under 500 lines.
- [x] Remove the Tauri runtime/build crate and move the Rust manifest and lock
      file to the repository root while preserving all original icon assets.
- [x] Remove the Svelte/Vite/Bun/Node.js web tree, configuration, lockfile, and
      package manifest; relocate the device artwork and shape references into
      `assets/` without changing their contents.
- [x] Rename the application directory to `src/`, move tests to `tests/`, and
      move UI verification notes to `doc/`.

## Validation record

- Baseline: `cargo test --locked --manifest-path src-tauri/Cargo.toml --lib`,
  with fresh `XDG_DATA_HOME` and `TMPDIR`: **68 passed, 0 failed, 0 ignored**.
  Existing warnings remain. The device-list smoke test started the local ADB
  daemon through `adb_client`; native unit tests must avoid that side effect.
- Backend extraction: shared modules now live in `src/`; the old Tauri
  entrypoint references those same sources rather than maintaining a duplicate.
  Both `cargo test --manifest-path native/Cargo.toml --lib` and
  `cargo test --manifest-path src-tauri/Cargo.toml --lib` passed **70 tests**.
  Config/filesystem tests use isolated fixtures; setup/device-list unit tests
  no longer contact the live ADB service.
- Background foundation: `cargo test --locked --manifest-path native/Cargo.toml
  --lib` passed **83 tests**, including bounded admission, independent jobs,
  worker failures, duplicate-request prevention, disconnect handling, and
  rejection of results for a previously selected device.
- Initial shell: **85 unit tests passed**, including clicks through all nine
  navigation destinations in dark/light themes and computed AA text contrast.
  Original Roboto/JetBrains font families and outlined Material icons are
  embedded with licenses. Unported screens are explicitly marked pending.
- Device overview: **87 unit tests passed**. The native window launched and
  exited through eframe's screenshot mode. Its post-swap capture was blank on
  this compositor, so a separate headless GPU capture example was added;
  dark/light UI renders were generated and inspected in `/tmp/opencode/oxide-ui`.
  No hardware writes or wireless changes were executed. CPU is labelled as a
  cumulative counter share to match what the reused backend actually computes.
- File/shell boundary preparation: **92 native unit tests passed**. Device
  paths are quoted, root/parent mutations are rejected, transfer errors are
  propagated, empty directories are detected with stat, and pulls refuse to
  overwrite existing files. Shell output is bounded and nonzero exit codes
  become errors instead of false success messages.
- Shell port: **95 native unit tests passed**. Headless clicks verify command
  submission without executing device work in render. Transcript formatting
  and export overwrite protection are tested. History is device-scoped and
  memory-bounded; long-running shell commands cannot be force-cancelled yet.
- Apps port: **104 native unit tests passed**, and **78 legacy backend tests
  passed**. Tests exercise filter changes, detail requests, batch selection,
  all six package actions, APK install/export command emission, confirmation
  accept/cancel/Escape, and stale package results. A selected APK no longer
  includes unrelated sibling APKs; split folders use Package Manager sessions
  and propagate staging/commit failures. Both themes were rendered at 640 and
  1180 points; this caught and fixed overlapping header controls and selected
  text colors. APK operations on real devices remain unverified.
- Files port: **111 native tests and 80 legacy backend tests passed**.
  Headless controls cover navigation, list/grid, selection, details, path copy,
  create/rename/delete confirmations, upload/download commands, and keyboard
  folder opening. Late folder responses are rejected. Path joining and transfer
  symlink rejection have regression coverage. Narrow/wide captures in both
  themes were inspected; no real device transfers or deletions were executed.
- Process port: **114 native tests and 81 legacy tests passed**. Regression
  tests first reproduced PID being parsed as CPU;
  parsing now follows the actual `ps` header and distinguishes RSS/virtual
  memory. Process rows/details/filter/refresh and confirmed SIGTERM use the
  shared workers. Missing CPU/thread/state fields are not invented. PID 0/1
  are protected and PID/name is checked again immediately before termination.
- Logcat port: **117 native unit tests passed**. Two-second polling reads a
  bounded 500-entry tail while visible; snapshots replace rather than append
  duplicate entries. Pause and local clear invalidate in-flight reads. Tests
  cover parser spacing, bounded retention, refresh/filter/copy/export/pause and
  clear controls. The UI explicitly distinguishes tail polling from lossless
  recording and local clear from clearing device buffers.
- Settings port: **120 native tests and 83 legacy backend tests passed**.
  Configuration load/save runs on workers and uses an atomic replacement.
  Old configs deserialize with appearance defaults; tests preserve existing
  paths/setup fields and reject invalid saves without corrupting the file.
  Theme, OLED, corners, accent, terminal font size, and performance interval
  are wired. Accent tones are adjusted for readable labels in both themes.
  Unsupported web-only settings and localStorage import are explicitly noted.
- Audit port: **124 native tests passed**. Recording is opt-in through saved
  configuration and runs on workers. A private instance stores at most 1000
  outcomes via atomic JSONL replacement; malformed history is not overwritten.
  Tests cover disabled recording, persistence, retention, explicit clear,
  outcome filters, export, and omission of command/output contents.
- Flasher port: **126 native tests passed**. Four legacy destinations remain;
  only USB discovery, read-only getvar inspection and local ROM scanning are
  wired. Async Fastboot reads have a ten-second deadline and run off the UI.
  Flash/erase/slot changes/OEM/sideload are explicitly unavailable rather than
  simulated. Plan scanning rejects invalid folders and excludes non-files;
  native tests do not enumerate USB or perform Fastboot writes.
- Test/module cleanup: the then-current manifest-based `cargo fmt`, Clippy, and
  `cargo test --tests` checks passed. The suite contains **126 unit tests and 2
  integration contract tests**. Unit tests now live in `tests/unit/`;
  worker execution and file details are separate modules. No native Rust source
  file exceeds 500 lines. The native application has no Tauri dependency. Linux
  build/launch was checked; hardware operations and other desktop platforms
  remain untested.
- Native cutover: the root `Cargo.toml` points to the maintained source in
  `src/`; `Cargo.lock` is at the root. The Tauri Rust runtime, build
  configuration, and CLI command were removed, and the original icon files were
  moved byte-for-byte to `assets/icons/`.
- Root manifest cutover: `cargo test --locked --tests` passed **126 unit tests
  and 2 contract tests**; `cargo build --locked`, `cargo clippy --locked
  --all-targets --all-features -- -D warnings`, and `cargo fmt --all --
  --check` passed, as did all 18 headless dark/light page captures from the
  native capture example. The native executable stayed up through an 8-second
  launch check. All six relocated icon files are byte-identical; other tracked
  art/font assets are unchanged.
- Full native cleanup: the Svelte, Vite, Bun, Node.js, and Tauri source and
  configuration trees were removed. `assets/device.svg` and
  `assets/shapes/` are byte-identical copies of the former artwork and
  reference sources. The root `Cargo.toml` remains the only build manifest.
- Editorial palette: ink/paper neutrals replace the warm accent, cards use a
  thin outline, corners are medium, and the accent presets are Ink/Graphite/
  Silver/Paper. `cargo test --locked --tests` passed **127 unit tests and 2
  contract tests**; formatting and Clippy are clean.
- Repository layout: application source is under `src/`, assets under `assets/`,
  unit and contract tests under `tests/`, and UI verification notes under
  `doc/`. `cargo test --locked --tests` passed **127 unit tests and 2 contract
  tests** after the move; formatting, Clippy, build, and capture rendering are
  clean.
- An unchecked item is not a claim of completion. Hardware-destructive
  operations require separate explicit authorization and are not smoke tests.

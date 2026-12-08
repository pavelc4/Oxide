# Native UI migration checks

This is verification of the migrated UI, not a claim of complete app parity or
hardware certification. Unported destinations remain explicitly marked pending.

## Direction

ENERGY 1 / RHYTHM 2 / MOTION 1, keeping the existing Oxide layout with a
black-and-white editorial palette.

- Colors: use ink/paper neutrals for surfaces and actions; retain red only for
  actual error states. Neutral surfaces keep both themes readable.
- Layout: keep the icon rail, device picker, package list, and detail pane;
  stack the list and detail pane at narrow desktop sizes.
- Typography/icons: embed the existing Roboto, JetBrains Mono, and outlined
  Material families so the app works offline with the same visual language.
- Panels/spacing: keep the existing screen composition, use finer panel outlines
  and medium corners to make sections distinct without adding decoration.
- Motion: immediate state feedback only; no looping decorative animation.
- Images: display the original device SVG; create no replacement artwork.

## Apps checkpoint

- PASS, controls: headless clicks cover filter changes, package details,
  select-visible/clear, launch/stop/enable/disable/clear/uninstall, install,
  export, and refresh. Device operations emit typed background commands, not
  simulated success results. Clipboard detail formatting is inspected in code.
- PASS, confirmation: accept emits the requested command; Cancel and Escape
  dismiss; changing devices disables acceptance and clears pending actions.
- PASS, states: empty/no-device and loading text are explicit; errors use the
  shared dismissible error surface. Old filters/device responses are rejected
  by request identity tests.
- PASS, themes/contrast: text/action pair contrast is computed in unit tests;
  selected controls use the on-primary color without a global text override.
- PASS, responsive layout: GPU-rendered narrow/wide captures inspected at
  640/1180 points in both themes; header controls no longer overlap the title.
- PASS, honesty/assets: fixture data exists only in tests/capture example and
  is marked as a fixture. Original assets are unchanged. No performance,
  security, usage, or compliance figures are invented.
- PASS, native implementation: source widgets, labelled inputs, button roles,
  focus/disabled states, and modal Escape handling are used directly in egui.
  HTML/CSS media and browser performance rules do not apply to this native UI.

Run `cargo run --locked --example capture_ui
-- /tmp/opencode/oxide-ui` for reproducible renders without device operations.

## Files checkpoint

- PASS, controls: headless clicks verify file properties, copy-path command,
  select-visible/clear, grid/list toggles, folder refresh/quick access, confirmed
  create/rename/delete/upload, and background download commands.
- PASS, keyboard: Enter selects a folder and the explicit Open control navigates
  into it, so folder access does not require double-clicking.
- PASS, data integrity: parent/root mutations and path traversal are rejected;
  transfers reject symbolic links and special files, and rename rejects an
  existing target. Unit fixtures do not call a live ADB service.
- PASS, states/responsiveness: loading/no-device/empty text and shared errors
  remain available. Folder identity tests reject stale responses. Captures at
  640/1180 points in dark/light themes were inspected; Quick Access collapses
  at narrow sizes and content remains vertically scrollable.
- PASS, direction: the original quick locations and file category labels are
  retained; no new artwork or fabricated device data is used.

## Process checkpoint

- PASS, controls: headless clicks cover row inspection, copy details, filter
  tabs, refresh, and termination confirmation in both themes. No kill command
  runs during UI tests; workers re-query PID/name before sending SIGTERM.
- PASS, honesty: CPU, thread counts, and process state are not fabricated;
  memory is explicitly labelled RSS or virtual. Regression tests reproduce
  and fix the legacy PID-as-CPU parser bug.
- PASS, safety: PID 0/1 termination is rejected before ADB access; device change
  clears the selection and late results are device-scoped.

## Logcat checkpoint

- PASS, controls: headless clicks in both themes cover pause/resume, priority
  filter, refresh, copy/export filtered entries, and clear. Export uses the
  tested no-overwrite background file writer. Auto-scroll is an explicit toggle.
- PASS, bounded/correct data: tests verify snapshot replacement, the 500-entry
  cap, late-result rejection after clear, and preservation of tags/spacing.
- PASS, states/honesty: no-device/loading/empty states and shared errors are
  explicit; the page labels polling limitations and local-only clear behavior.
- PASS, identity: same font/surface language, no fabricated production logs.

## Settings checkpoint

- PASS, controls: theme/corner/seed preview, save, and reload are exercised by
  headless clicks. Saved transport paths/setup state are preserved. OLED,
  terminal font size, and performance interval are wired to runtime behavior.
- PASS, persistence: isolated fixtures verify old config compatibility, atomic
  replacement, round-trip values, and rejection of invalid saves without
  changing the previous file. Config I/O runs outside rendering.
- PASS, contrast/focus: accent text and on-accent contrast are calculated for
  seed choices in light/dark/OLED; labelled fields draw a visible focus border.
- PASS, honesty: web-only controls with no native implementation are described
  as unavailable; no sound, auto-connect, or permission-grant action is faked.

## Audit checkpoint

- PASS, opt-in/privacy: isolated tests verify disabled mode writes no file,
  enabled outcomes persist, history is bounded, and raw command/output data
  is not captured. Device serials are explicitly disclosed in Settings.
- PASS, controls: filters, refresh, export, clear/cancel/confirm are exercised
  headlessly. No device is required to read or clear local history.
- PASS, file integrity: malformed history is preserved on append error; writes
  use atomic replacement and I/O failures are reported to the user.
- PASS, data honesty: only actual completed worker outcomes are recorded;
  unavailable legacy severity/duration fields are not invented.

## Flasher checkpoint

- PASS, controls: headless clicks verify four tabs, device discovery, variable
  reads, and folder scan command emission. Local ROM fixtures verify partition
  names/sizes without device access. USB reads are bounded by a deadline.
- PASS, scope/honesty: flash, erase, boot-slot writes, OEM/lock commands and
  sideload remain explicitly unavailable. No progress or success is invented.
- PASS, states: disconnected/discovery/loading/empty-plan and variable-read
  states are visible; errors use the shared dismissible error surface.

Real-device install/export, file transfers, and destructive actions have not been executed.
Headless command-emission checks do not prove hardware operation success.

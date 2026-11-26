# DecoyMe

Local-first Tauri v2 desktop app for Windows and Linux. It includes provider
setup, OS keychain storage, per-display calibrated screen-region capture, change-based
vision monitoring, reply suggestions, optional automatic sending, a system
tray, and the emergency-stop shortcut.

## Safety and screen capture

Automatic region detection sends one full-screen image to the configured vision provider only after the user clicks Auto-detect. Manual calibration is available as a fallback. Calibration is saved separately per display. Monitoring captures only the selected region and starts only after the user clicks Start. Automatic sending is
off by default and must be enabled in Safety settings. When enabled, DecoyMe
waits the configured 1.5–3 second delay, clicks the marked composer point, pastes the proposed reply, and presses Enter. Select the conversation region and click the exact
composer location before saving calibration. Sensitive or uncertain decisions pause the session. Use the
notch Stop control or `Ctrl+Shift+X` to stop immediately. Clipboard restoration
is best-effort because some desktops do not allow clipboard reads.

## Prerequisites

- Node.js 20+ and npm
- Rust stable and the Tauri v2 prerequisites for your platform

Ubuntu/Debian build packages commonly required by Tauri, screen capture, and
desktop input:

```sh
sudo apt update
sudo apt install build-essential curl wget file libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf \
  libwebkit2gtk-4.1-dev libgtk-3-dev libglib2.0-dev \
  libxcb1-dev libxrandr-dev libdbus-1-dev libpipewire-0.3-dev \
  libwayland-dev libxtst-dev
```

Wayland compositors may restrict global screenshots, pointer control, and
always-on-top placement. DecoyMe does not bypass those controls. Grant screen
capture permissions when prompted; X11/XWayland may be needed for input
automation on some systems.

## Run

```sh
npm install
npm run tauri dev
```

Frontend-only preview: `npm run dev`. Screen capture and desktop input require
the native Tauri runtime.

## Build and package

```sh
npm run build
npm run tauri build
```

Tauri bundle targets are configured for AppImage, deb, MSI, and NSIS. Build and
signing requirements vary by operating system. Linux behavior and Windows
window positioning still require native-device verification.

## Data handling

Non-secret preferences use the Tauri store. API keys are kept in the operating
system credential store (Windows Credential Manager / Linux Secret Service);
availability of a desktop keyring is required. Selected screen regions are
held in memory for analysis and are not saved. Optional user-provided chat
context is saved with local preferences and sent to the configured provider
alongside the selected region when analyzing messages. The rolling eight-reply
context and activity entries exist only in memory during the app session.

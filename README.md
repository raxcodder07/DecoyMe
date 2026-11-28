<div align="center">
  <img src="assets/decoyme-banner.svg" alt="DecoyMe — a calmer way to keep conversations moving" width="100%" />
  <br />
  <p><strong>Local-first desktop reply assistance that learns your tone and keeps you in control.</strong></p>
  <p>
    <a href="https://github.com/raxcodder07/DecoyMe/blob/main/LICENSE"><img alt="MIT License" src="https://img.shields.io/github/license/raxcodder07/DecoyMe?style=flat-square&color=8ed4a6"></a>
    <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square&logo=tauri&logoColor=white">
    <img alt="React 18" src="https://img.shields.io/badge/React-18-61DAFB?style=flat-square&logo=react&logoColor=black">
    <img alt="Platforms: Windows and Linux" src="https://img.shields.io/badge/platforms-Windows%20%7C%20Linux-66776c?style=flat-square">
  </p>
</div>

## Download & Install

**[Latest Release →](https://github.com/raxcodder07/DecoyMe/releases/latest)**

| Platform | Download | Install |
|----------|----------|---------|
| **Windows** | `.msi` or `.exe` | Run installer → *More info → Run anyway* if SmartScreen appears |
| **Linux (Debian/Ubuntu)** | `.deb` | `sudo apt install ./DecoyMe_*_amd64.deb` |
| **Linux (Portable)** | `.AppImage` | `chmod +x ./DecoyMe_*_amd64.AppImage && ./DecoyMe_*_amd64.AppImage`<br>*(Ubuntu 24.04+: `sudo apt install libfuse2t64` if needed)* |

---

## Meet DecoyMe

DecoyMe watches a chat area you choose, asks your configured AI provider to understand new messages, and suggests replies in your voice. Review and send replies yourself, or turn on optional auto-send when you are ready.

It is a native desktop app built with Tauri, React, and Rust. Your settings stay on your device, while message analysis is sent to the AI provider you configure.

## Why it feels different

- **Your tone, your context.** Set a persona, preferred reply length, language, and personal context so suggestions feel more like you.
- **Works with your model.** Connect supported providers including OpenAI, Anthropic, OpenRouter, Gemini-compatible APIs, DeepSeek, Mistral, xAI, Groq, NVIDIA, Ollama, or a custom endpoint.
- **You choose the boundaries.** Select a chat region and composer location, review suggestions, and keep automatic sending off until you explicitly enable it.
- **A fast stop is always close.** Stop monitoring from the floating control or use `Ctrl+Shift+X`.
- **Desktop-first and local-first.** Preferences stay on your computer; API credentials use the operating system credential store.

## Get started

### Requirements

- Node.js 20 or newer and npm
- Rust stable
- The [Tauri v2 prerequisites](https://tauri.app/start/prerequisites/) for your operating system

Ubuntu/Debian packages commonly required for development:

```sh
sudo apt update
sudo apt install build-essential curl wget file libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf \
  libwebkit2gtk-4.1-dev libgtk-3-dev libglib2.0-dev \
  libxcb1-dev libxrandr-dev libdbus-1-dev libpipewire-0.3-dev \
  libwayland-dev libxtst-dev
```

### Run locally

```sh
git clone https://github.com/raxcodder07/DecoyMe.git
cd DecoyMe
npm install
npm run tauri dev
```

To preview only the web interface, run `npm run dev`. Screen capture and desktop input need the native Tauri runtime.

## Set up your first chat

1. Choose a provider, model, and API key. Test the connection before continuing.
2. Open **Settings → Persona** to adjust your style and add personal chat context.
3. Open **Settings → Calibration** and select the chat area. Mark the composer location precisely, then save.
4. Start DecoyMe. Check the first suggestions and tune your persona or context as needed.
5. If you want unattended sending, enable **Auto-send** in Safety settings. It is off by default.

## Privacy and safety

DecoyMe only monitors after you start it. Automatic region detection sends one full-screen preview to your configured vision provider when you click **Auto-detect**. After calibration, monitoring captures only the selected region. Screen images are held in memory and are not saved by DecoyMe.

When analyzing messages, DecoyMe sends the selected region, your configured context, and recent in-session reply context to your selected provider. Review that provider's privacy and retention terms before use. API keys are stored in the operating system credential store (Windows Credential Manager or Linux Secret Service). A working desktop keyring is required.

Automatic sending is off by default. If enabled, DecoyMe waits the configured delay, clicks the saved composer position, pastes the reply, and presses Enter. Check the calibration carefully and keep the emergency stop shortcut handy. Uncertain or sensitive messages can be paused for your attention. Clipboard restoration is best-effort because some desktops restrict clipboard reads.

Wayland compositors may restrict screenshots, pointer control, or always-on-top windows. DecoyMe does not bypass those protections. Grant screen capture access when prompted; some input automation may require X11/XWayland.

## Build

```sh
npm run build
npm run tauri build
```

Bundle targets are configured for AppImage, deb, MSI, and NSIS. Packaging and signing requirements differ by operating system. Linux behavior and Windows window positioning still need verification on native devices.

## Contributing

Issues and pull requests are welcome. For a bug report, include your operating system, steps to reproduce, and relevant error text. **Never include API keys, private messages, or unredacted screenshots.**

## License

DecoyMe is available under the [MIT License](LICENSE).

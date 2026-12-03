# Local Share

Desktop app (Windows and Linux) that shares files on your local network. It starts a local web server on your device IP. Any device on the same network can open the page and download the files.

## Features

- GUI built with Rust and eframe (egui)
- Workspace with 3 crates: core (business rules), web (website and server), gui
- Localization (i18n) with JSON files in `locales/`. Fallback language: English. Supported language for now: English
- Starts and stops a local server
- Shows the server address (IP and port)
- Add and remove files to share
- Web page that lists files and allows download
- Works on Windows and Linux

## How to use

1. Open Local Share.
2. Add the files you want to share.
3. Start the server.
4. On another device, open the address shown in the app (example: `http://192.168.0.10:8080`).
5. Download the files.

## Requirements

- Rust (stable)
- Linux: packages needed by eframe (`libxkbcommon`, `libwayland`, `libgl`, `libx11`)

## Build and run

```bash
cargo run --release -p local-share-gui
```

## Test

```bash
cargo test
```

Every new feature and bug fix must have unit tests that do not depend on the UI.

## Documentation

| File | Content |
|---|---|
| [AGENTS.md](AGENTS.md) | Rules for AI agents and contributors |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Layers, modules and data flow |
| [docs/UI-DESIGN.md](docs/UI-DESIGN.md) | UI behavior and style |
| [docs/SECURITY.md](docs/SECURITY.md) | Security rules |

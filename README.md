# Lumen+

An event-driven "Dynamic Island" for Windows 10+, written in Rust with a [Slint](https://slint.dev/) UI.

Lumen+ is an extended fork of [Lumen by Risuleia](https://github.com/Risuleia/Lumen) (MIT). The original project provides the island shell, media and notification handling. This fork builds on it with system panels, a file shelf, clipboard history, an AI chat panel and more. See [Credits](#credits).

> **Status:** early development (v0.3.0, Phase 0 foundation). Expect rough edges and breaking changes.

## Features

Inherited from upstream Lumen:

- Floating island pill that expands for media playback and notifications
- Event-driven core, so it sits idle when nothing is happening

Added in Lumen+ (work in progress):

- Capsule idle pill and a home layout with a clock card
- System panel: CPU / memory stats, battery, volume, brightness, Wi-Fi, Bluetooth and network
- Clipboard history panel
- File shelf for temporarily holding files
- Developer panel
- Global hotkey support and fullscreen detection (the island stays out of the way)
- AI chat panel, voice input and screenshot capture modules (`core/src/ai.rs`, `voice.rs`, `screenshot.rs`)
- Settings screen and reusable UI components (cards, rings, bars, toggles, tabs)

## Requirements

- Windows 10 or later
- [Rust](https://www.rust-lang.org/tools/install) (edition 2024, so a recent stable toolchain)
- Visual Studio Build Tools (MSVC) for the Windows target

## Build from source

```powershell
git clone https://github.com/yatharthchopra2424/lumen-plus.git
cd lumen-plus
cargo build --release
```

The binary is written to `target/release/`. For a faster development loop use `cargo run`.

The `setup.iss` file is an [Inno Setup](https://jrsoftware.org/isinfo.php) script for building a Windows installer.

## Project layout

| Path | Purpose |
|---|---|
| `core/` | `lumen_core`: services (battery, network, clipboard, hotkeys and so on), event loop, config |
| `ui/` | Slint UI, window and platform integration |
| `assets/`, `demos/` | Images and demo media |
| `docs/` | Design notes and plans |

See [ARCHITECTURE.md](./ARCHITECTURE.md) for the event flow and module design, and [CONTRIBUTING.md](./CONTRIBUTING.md) for how to contribute.

## Configuration

The AI features call an NVIDIA-hosted model API. Add your own NVIDIA API key in the app's Settings screen. Keys are entered locally and are not part of this repository. Do not commit credentials.

## Credits

- Original project: [Risuleia/Lumen](https://github.com/Risuleia/Lumen), copyright (c) 2026 Risuleia, MIT licensed.
- Lumen+ additions by [Yatharth Chopra](https://github.com/yatharthchopra2424).

## License

MIT. See [LICENSE](./LICENSE). The upstream copyright notice is retained as the license requires.

# Lumen+ — Full Documentation & Implementation Plan

> **Status**: Awaiting Approval  
> **Base**: [github.com/Risuleia/Lumen](https://github.com/Risuleia/Lumen) v0.2.1  
> **Stack**: Rust (stable 1.85+) · Slint 1.14 · Windows 10+  
> **Goal**: Evolve Lumen into a full-featured, event-driven Dynamic Island — without sacrificing its native Rust/Slint footprint or turning it into a dashboard.

---

## Table of Contents

1. [Project Philosophy & Rules](#1-project-philosophy--rules)
2. [Architecture Overview](#2-architecture-overview)
3. [Feature Tiers](#3-feature-tiers)
4. [Codebase Structure](#4-codebase-structure)
5. [State Machine Design](#5-state-machine-design)
6. [Event Bus Design](#6-event-bus-design)
7. [Feature Module Specs](#7-feature-module-specs)
8. [Performance Budget & Rules](#8-performance-budget--rules)
9. [Configuration Schema](#9-configuration-schema)
10. [UI / Rendering Strategy](#10-ui--rendering-strategy)
11. [Phased Implementation Milestones](#11-phased-implementation-milestones)
12. [What We Will NOT Build](#12-what-we-will-not-build)

---

## 1. Project Philosophy & Rules

### The Golden Rules (Non-Negotiable)

> [!IMPORTANT]
> These rules govern every line of code written for Lumen+.

| Rule | Rationale |
|------|-----------|
| **Event-driven, never polling** | No `loop { sleep(100ms); check_everything() }` — use Windows callbacks, WinRT events, MPMC channels |
| **Lazy initialization** | Every feature module is `None` until its first event fires. Never pre-allocate a service that isn't needed |
| **Zero idle background work** | Idle CPU target is ~0%. If there's nothing to show, nothing runs |
| **One state machine rules the UI** | No feature talks directly to the UI. All state flows through one central `StateMachine` |
| **Hard resource caps** | Clipboard: 20 entries max. Cache TTLs enforced. Images resized on ingest |
| **No WebView2 / WPF / React** | Pure Rust + Slint for both the island and settings. No browser runtime |
| **No SQLite unless proven necessary** | Config is a flat JSON file. Clipboard is bounded in-memory. No ORM |
| **Every module is opt-out** | Every Tier 1/2/3 feature can be disabled independently via config |

---

## 2. Architecture Overview

```
                        ┌─────────────────────────────┐
                        │          LUMEN+ UI           │
                        │     Rust + Slint Renderer    │
                        │  island.slint / media.slint  │
                        └──────────────┬───────────────┘
                                       │  read-only UI model
                                ┌──────▼──────┐
                                │ State Machine│
                                │  (Central)  │
                                └──────┬──────┘
                                       │  emits UI model updates
                                ┌──────▼──────┐
                                │ Event Router │
                                └──────┬──────┘
                                       │
                           ┌───────────▼───────────┐
                           │     MPMC Event Bus      │
                           │  crossbeam_channel      │
                           └───┬───────┬────────┬───┘
                               │       │        │
                    ┌──────────▼─┐  ┌──▼──────┐ ┌▼──────────────┐
                    │  Windows   │  │Feature  │ │   Optional     │
                    │  Platform  │  │Modules  │ │   Modules      │
                    │  Events    │  │(Core)   │ │  (Opt-in)      │
                    └─────┬──────┘  └──┬──────┘ └─────┬─────────┘
                          │            │               │
              ┌───────────┼────────────┼───────────────┼──────────┐
              │           │            │               │          │
           SMTC        WinRT        Win32         WMI/API     GitHub
          (Media)   (Notif/Cam)  (Volume/HID)   (Battery)    (Dev)
              │           │            │               │
              └───────────┴─────── Lazy Init ──────────┘
                                       │
                               Event-driven updates only
```

---

## 3. Feature Tiers

### Tier 1 — Core (Always Available, Lightweight)

These are event-driven and cost near-zero at idle. Lumen already has some of these.

| Feature | Lumen 0.2.1 | Lumen+ | Windows API |
|---------|-------------|--------|-------------|
| Media controls (SMTC) | ✅ | ✅ keep | `GlobalSystemMediaTransportControlsSessionManager` |
| Album art + playback | ✅ | ✅ keep | SMTC |
| Play/pause/prev/next | ✅ | ✅ keep | SMTC |
| Progress / seek | ✅ | ✅ keep | SMTC timeline |
| Windows toast notifications | ✅ | ✅ keep | `UserNotificationListener` |
| Camera privacy indicator | ✅ | ✅ keep | WinRT DeviceWatcher |
| Microphone privacy indicator | ✅ | ✅ keep | WinRT DeviceWatcher |
| Fullscreen auto-hide | ✅ | ✅ keep | Win32 `GetForegroundWindow` |
| Audio visualizer (FFT) | ✅ | ✅ keep | WASAPI loopback (on-demand only) |
| System tray + auto-update | ✅ | ✅ keep | tray-icon crate |
| **Volume HUD** | ❌ | ✅ add | `IAudioEndpointVolume` + WASAPI notify |
| **Brightness HUD** | ❌ | ✅ add | `WmiMonitorBrightness` / `SetDeviceGammaRamp` |
| **Battery status** | ❌ | ✅ add | `GetSystemPowerStatus` + `RegisterPowerSettingNotification` |
| **Wi-Fi status** | ❌ | ✅ add | `WlanGetAvailableNetworkList` / WinRT `WiFiAdapter` |
| **Bluetooth status** | ❌ | ✅ add | WinRT `BluetoothAdapter` |
| **Global hotkey** | ❌ | ✅ add | `RegisterHotKey` Win32 |
| **Clock (idle state)** | ❌ | ✅ add | `GetLocalTime` — ticked from existing Slint timer |

### Tier 2 — Lazy Modules (Opt-in, Load on First Use)

These modules are `None` until activated. They are initialized on first relevant event and can be unloaded.

| Feature | Poll Strategy | Data Cap | TTL |
|---------|--------------|----------|-----|
| **Clipboard history** | WinRT `Clipboard::ContentChanged` event | 20 entries, text/path only, images → 256×256 JPEG | Session |
| **Calendar / agenda** | Query only on user open | 3 upcoming events | 5 min |
| **CPU / RAM monitor** | 250ms while expanded, 5s collapsed, 0 hidden | Live float | — |
| **Network speed** | 1s while expanded, 10s collapsed, 0 hidden | Live float | — |
| **File shelf** | Drag-and-drop event | Path only, thumbnail on-demand | Session |
| **Webcam preview** | On user activation only | Frame buffer, released on close | — |
| **Weather** | Fetch on open, cache | Single `WeatherSnapshot` struct | 30 min |

### Tier 3 — Developer Modules (Explicitly Opt-in)

| Feature | Trigger |
|---------|---------|
| GitHub notifications | Polling every 60s (background thread, dormant when hidden) |
| Build status display | Named pipe / webhook listener |
| Pomodoro timer | UI button |
| Git status | On hotkey, queries `git status` once |
| Docker container status | WS listener to Docker daemon |
| Port / service monitor | TCP probe on config-listed ports |

---

## 4. Codebase Structure

```
lumen-plus/
├── Cargo.toml                  # workspace
├── Cargo.lock
├── rustfmt.toml
├── setup.iss                   # Inno Setup installer
├── assets/
│   ├── fonts/
│   ├── images/
│   └── lumen.ico
│
├── core/                       # lumen-core crate (platform layer)
│   └── src/
│       ├── lib.rs
│       ├── bus.rs              # MPMC event bus (crossbeam)
│       ├── events.rs           # IslandEvent enum (all events)
│       ├── runtime.rs          # Arc<RwLock<T>> shared state
│       ├── config.rs           # JSON config load/save
│       ├── cache.rs            # TTL cache utility
│       └── services/
│           ├── mod.rs
│           ├── media.rs        # SMTC (existing)
│           ├── notifications.rs# WinRT notifications (existing)
│           ├── microphone.rs   # existing
│           ├── camera.rs       # existing
│           ├── audio.rs        # WASAPI FFT (existing)
│           ├── volume.rs       # NEW: IAudioEndpointVolume
│           ├── brightness.rs   # NEW: WMI brightness
│           ├── battery.rs      # NEW: GetSystemPowerStatus
│           ├── wifi.rs         # NEW: WinRT WiFiAdapter
│           ├── bluetooth.rs    # NEW: WinRT BluetoothAdapter
│           ├── clipboard.rs    # NEW: WinRT Clipboard events
│           ├── calendar.rs     # NEW: WinRT Appointments (lazy)
│           ├── network.rs      # NEW: GetIfTable2 (lazy)
│           ├── system.rs       # NEW: PDH CPU/RAM (lazy)
│           ├── weather.rs      # NEW: HTTP fetch (lazy)
│           ├── shelf.rs        # NEW: Drag/drop PathBuf store
│           ├── webcam.rs       # NEW: MediaCapture (lazy)
│           └── developer/
│               ├── mod.rs
│               ├── github.rs
│               ├── pomodoro.rs
│               └── build.rs
│
└── ui/                         # lumen binary crate (Slint UI)
    ├── Cargo.toml
    ├── build.rs
    └── src/
    │   ├── main.rs
    │   ├── app.rs              # top-level Lumen+ wiring
    │   ├── state_machine.rs    # NEW: central IslandState FSM
    │   ├── geometry.rs
    │   ├── sync.rs
    │   └── platform/
    │       ├── mod.rs
    │       ├── window.rs
    │       ├── clickthrough.rs
    │       ├── cursor.rs
    │       ├── fullscreen.rs
    │       ├── tray.rs
    │       ├── toast.rs
    │       └── updater.rs
    └── ui/
        ├── Shell.slint
        ├── Island.slint         # island shell + animation
        ├── global.slint         # IslandData + all globals
        ├── types.slint
        ├── theme/
        │   ├── Colors.slint
        │   └── Metrics.slint
        ├── components/
        │   ├── SpectrumBars.slint
        │   ├── MediaControls.slint
        │   ├── Timeline.slint
        │   ├── BatteryIcon.slint    # NEW
        │   ├── WifiIcon.slint       # NEW
        │   └── BluetoothIcon.slint  # NEW
        └── layouts/
            ├── Idle.slint           # slim notch (clock + status icons)
            ├── Media.slint
            ├── Notification.slint
            ├── Volume.slint         # NEW HUD
            ├── Brightness.slint     # NEW HUD
            ├── Battery.slint        # NEW
            ├── Clipboard.slint      # NEW
            ├── Calendar.slint       # NEW
            ├── System.slint         # NEW (CPU/RAM/Net)
            ├── FileShelf.slint      # NEW
            ├── Weather.slint        # NEW
            └── Developer.slint      # NEW
```

---

## 5. State Machine Design

```rust
/// Central island FSM — only state machine talks to the UI renderer
pub enum IslandState {
    /// Pill hidden above screen (fullscreen app detected)
    Hidden,
    /// Slim pill visible at top, no content active
    Idle,
    /// Briefly peeking — event just arrived, island sliding in
    Peek { content: IslandContent, expires_at: Instant },
    /// Animating from Peek to Expanded
    Expanding { content: IslandContent },
    /// Fully expanded — user is interacting
    Expanded { content: IslandContent },
    /// Animating from Expanded back to Idle
    Collapsing,
}

pub enum IslandContent {
    Media,
    Notification,
    VolumeHud,
    BrightnessHud,
    Battery,
    Clipboard,
    Calendar,
    System,
    FileShelf,
    Weather,
    Developer,
}
```

**Transition table:**

| From | Event | To |
|------|-------|----|
| `Hidden` | Fullscreen ends | `Idle` |
| `Idle` | Any `IslandEvent` | `Peek { content, +4s TTL }` |
| `Peek` | User hovers | `Expanding` |
| `Peek` | TTL expires (no hover) | `Idle` |
| `Expanding` | Animation complete | `Expanded` |
| `Expanded` | User clicks away / FocusLost | `Collapsing` |
| `Collapsing` | Animation complete | `Idle` |
| `Any` | Fullscreen app foreground | `Hidden` |

---

## 6. Event Bus Design

```rust
pub enum IslandEvent {
    // Tier 1 — always active
    MediaChanged(MediaState),
    MediaPositionTick,
    NotificationReceived(NotificationState),
    NotificationDismissed(u64),
    VolumeChanged(f32),          // 0.0–1.0
    BrightnessChanged(u8),       // 0–100
    BatteryChanged(BatteryState),
    WifiChanged(WifiState),
    BluetoothChanged(BluetoothState),
    CameraActive(bool),
    MicrophoneActive(bool),
    HotkeyPressed,
    FullscreenChanged(bool),

    // Tier 2 — lazy, fire only when module is loaded
    ClipboardChanged(ClipboardEntry),
    CalendarUpdated(Vec<CalendarEvent>),
    CpuRamUpdated(SystemSnapshot),
    NetworkUpdated(NetworkSnapshot),
    FileDropped(PathBuf),
    WeatherUpdated(WeatherSnapshot),

    // Tier 3 — dev, opt-in
    GithubNotification(GithubEvent),
    BuildCompleted(BuildResult),
    PomodoroTick(u32),
}
```

**Flow:**
```
Windows API callback
       ↓
   parse event
       ↓
  EventSender.send(IslandEvent)
       ↓
  background thread receives
       ↓
  slint::invoke_from_event_loop
       ↓
   state_machine.transition(event)
       ↓
   sync_shell() → Slint UI model
       ↓
   Slint renderer repaints
```

---

## 7. Feature Module Specs

### Volume HUD
- **Trigger**: `IAudioEndpointVolume::RegisterControlChangeNotify` callback (zero polling)
- **Display**: pill slides down, shows speaker icon + level bar, auto-dismisses after 2s
- **Data**: `f32` (0.0–1.0), mute bool
- **Idle cost**: 0 CPU (callback-only)

### Brightness HUD
- **Trigger**: WMI `WmiMonitorBrightnessMethods` event or HID `IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS`
- **Display**: sun icon + level bar, auto-dismisses after 2s
- **Idle cost**: 0 CPU

### Battery
- **Trigger**: `RegisterPowerSettingNotification(GUID_BATTERY_PERCENTAGE_REMAINING)`
- **Idle display**: battery icon + % in Idle notch right slot (no extra thread)
- **Idle cost**: 0 CPU (OS-notified)

### Wi-Fi
- **Trigger**: WinRT `NetworkInformation::NetworkStatusChanged` event
- **Display**: Wi-Fi icon in Idle notch, SSID on expand
- **Idle cost**: 0 CPU

### Clipboard
- **Trigger**: WinRT `Clipboard::ContentChanged`
- **Storage**:
  ```rust
  struct ClipboardEntry {
      kind: ClipboardKind,          // Text | Image | FilePath
      text: Option<String>,
      image_thumb: Option<Arc<Vec<u8>>>,  // JPEG 256x256 max
      file_path: Option<PathBuf>,
      created_at: SystemTime,
  }
  const MAX_CLIPBOARD_ITEMS: usize = 20;
  ```
- **Idle cost**: 0 CPU (event-only)

### Calendar / Agenda
- **Trigger**: user opens calendar panel OR first hotkey press
- **Query**: WinRT `AppointmentManager` → next 3 events, cached 5 min
- **Flow**: `Idle → user opens → query → cache → display → TTL → discard`
- **Idle cost**: 0 CPU

### CPU / RAM
- **Rate**: 0 when hidden, 5s when Idle, 250ms when Expanded
- **API**: `GlobalMemoryStatusEx` + PDH `\Processor(_Total)\% Processor Time`
- **Idle cost**: near-zero (5s interval, no render when collapsed)

### File Shelf
- **Trigger**: WM_DROPFILES on island window
- **Storage**: `Vec<ShelfItem>` where `ShelfItem { path: PathBuf, thumbnail: Option<Arc<Image>> }`
- **Rule**: Never read file content. Thumbnail generated lazily on-demand via WIC
- **Idle cost**: 0 CPU

### Webcam Preview
- **Trigger**: user activates webcam panel
- **Flow**:
  ```
  User opens webcam → Initialize MediaCapture → Display frames
  User closes → Stop stream → Release device immediately
  ```
- **Idle cost**: 0 CPU, 0 device access

### Audio Visualizer
- **Rule (existing)**: WASAPI loopback only active while visualizer is visible
- **Enforce**: Stop capture immediately when media panel collapses

---

## 8. Performance Budget & Rules

| Metric | Target |
|--------|--------|
| Idle CPU | ~0% |
| Idle RAM | <50 MB |
| Expanded RAM | <80 MB |
| Startup time | <1 second |
| Disk footprint | <30 MB |
| Clipboard entries | 20 max |
| Camera device access | 0 when inactive |
| Audio WASAPI capture | 0 when visualizer off |
| System polling | None (OS event callbacks only) |
| Animation triggers | Event-driven only (no idle render loop) |

### Mandatory Checks Before Merging Any Feature

- [ ] Feature has a test showing idle CPU = 0 when not in use
- [ ] No `loop { sleep(...); poll_X() }` patterns
- [ ] Hard data caps enforced in code, not just documentation
- [ ] Module is behind a config flag that defaults to `true` but can be disabled
- [ ] Slint UI only instantiates the currently active content panel

---

## 9. Configuration Schema

**Location**: `%APPDATA%\LumenPlus\config.json`

```json
{
  "theme": "system",
  "animation": "spring",
  "trigger": "hover",
  "idle_notch": true,
  "idle_clock": true,
  "idle_battery": true,
  "idle_wifi": true,
  "idle_bluetooth": false,

  "show_media": true,
  "show_notifications": true,
  "show_volume_hud": true,
  "show_brightness_hud": true,

  "show_clipboard": true,
  "clipboard_limit": 20,

  "show_calendar": true,
  "calendar_ttl_secs": 300,

  "show_system_stats": true,
  "system_poll_collapsed_secs": 5,
  "system_poll_expanded_ms": 250,

  "show_network": true,
  "show_file_shelf": true,
  "show_weather": false,
  "weather_location": "",
  "weather_ttl_secs": 1800,

  "show_webcam": false,
  "show_developer": false,

  "auto_hide_fullscreen": true,
  "global_hotkey": "Win+Shift+I",
  "startup": true
}
```

---

## 10. UI / Rendering Strategy

### Idle Notch
```
┌────────────────────────────────────┐
│  🔋87%   10:47    ▲ WiFi  🔵       │
└────────────────────────────────────┘
```
- Left: battery %
- Center: clock
- Right: Wi-Fi + Bluetooth status dots
- Height: 32px, fully rounded pill, always visible
- No CPU usage — clock ticked by existing Slint `Timer { interval: 1min }`

### Peek State (auto-dismisses in 4s)
```
┌─────────────────────────────────────┐
│ 🔊  Volume  ████████░░  72%        │
└─────────────────────────────────────┘
```

### Expanded State
- Only the active content panel is instantiated in the Slint component tree
- Swipe/scroll between panels is a future stretch goal, not Phase 1

### Animation Properties (only animate these, nothing else)
- `width`
- `height`
- `border-radius`
- `opacity`
- `y` translation
- `scale`

---

## 11. Phased Implementation Milestones

### Phase 0 — Foundation (Week 1)
> Freeze `v1-core` branch. Set up repo, CI, and project skeleton.

- [ ] Fork Lumen 0.2.1, rename to `lumen-plus`
- [ ] Initialize new `Cargo.toml` workspace structure
- [ ] Add `core/src/config.rs` with JSON load/save
- [ ] Add `core/src/cache.rs` with TTL utility
- [ ] Introduce `IslandState` FSM in `ui/src/state_machine.rs`
- [ ] Expand `IslandEvent` enum with all Tier 1/2/3 events (stubs)
- [ ] Set up GitHub Actions CI (cargo check + clippy)
- [ ] Write `CONTRIBUTING.md` and `ARCHITECTURE.md`

### Phase 1 — Tier 1 Core Additions (Week 2-3)
> No new UI yet. Plumb data to existing Slint globals.

- [ ] `volume.rs` — `IAudioEndpointVolume` callback → `VolumeChanged` event
- [ ] `brightness.rs` — WMI event → `BrightnessChanged`
- [ ] `battery.rs` — `RegisterPowerSettingNotification` → `BatteryChanged`
- [ ] `wifi.rs` — `NetworkStatusChanged` → `WifiChanged`
- [ ] `bluetooth.rs` — WinRT `BluetoothAdapter` → `BluetoothChanged`
- [ ] `hotkey.rs` — `RegisterHotKey` → `HotkeyPressed`
- [ ] Update `global.slint` with new Slint properties for all above
- [ ] Update `Idle.slint` — clock + battery + wifi icons in idle pill
- [ ] Add `layouts/Volume.slint` — HUD peek card
- [ ] Add `layouts/Brightness.slint` — HUD peek card
- [ ] Wire all through `state_machine.rs`

### Phase 2 — Tier 2 Lazy Modules (Week 4-5)

- [ ] `clipboard.rs` — WinRT `Clipboard::ContentChanged` → bounded 20-entry store
- [ ] `layouts/Clipboard.slint` — scrollable list card
- [ ] `calendar.rs` — lazy query on open, 5-min TTL
- [ ] `layouts/Calendar.slint` — 3-event list card
- [ ] `system.rs` — PDH/GlobalMemory with rate-limited polling
- [ ] `layouts/System.slint` — CPU/RAM/Network display
- [ ] `network.rs` — `GetIfTable2` lazy sampler
- [ ] `shelf.rs` — WM_DROPFILES → PathBuf store, WIC thumbnail lazy
- [ ] `layouts/FileShelf.slint` — drag/drop card
- [ ] `weather.rs` — HTTP fetch, 30-min cache
- [ ] `layouts/Weather.slint` — weather card

### Phase 3 — Developer Modules (Week 6)

- [ ] `developer/github.rs` — poll GitHub API (60s, dormant when hidden)
- [ ] `developer/pomodoro.rs` — timer state, no external deps
- [ ] `developer/build.rs` — named pipe listener
- [ ] `layouts/Developer.slint` — dev card (build status, GitHub, Pomodoro)
- [ ] Config flag `show_developer: false` default

### Phase 4 — Settings UI (Week 7)

- [ ] `ui/ui/layouts/Settings.slint` — pure Slint settings panel
- [ ] Live reload config without restart
- [ ] Tray menu → "Open Settings"
- [ ] Preview mode in settings

### Phase 5 — Polish & Packaging (Week 8)

- [ ] Full benchmarking against performance budget table
- [ ] Installer update (`setup.iss`) — rename to `LumenPlus`
- [ ] Auto-updater pointing to new releases
- [ ] README.md rewrite with full feature list + GIFs
- [ ] GitHub release `v0.3.0-plus`

---

## 12. What We Will NOT Build

> [!CAUTION]
> Scope creep is the biggest risk. The following are explicitly out of scope.

| Feature | Reason |
|---------|--------|
| Multiple panels visible simultaneously | Defeats the event surface design |
| WebView2 / React / WPF settings | No browser runtime in native Rust project |
| SQLite or embedded DB | Flat JSON + bounded in-memory is sufficient |
| Unlimited clipboard | Hard cap 20 entries, always |
| Always-running audio capture | WASAPI only when visualizer is visible |
| Always-open webcam | Webcam initialized only while user is viewing preview |
| AI / LLM integration | Out of scope for this version |
| Multi-monitor per-display islands | Stretch goal only, not Phase 1–5 |
| Taskbar replacement | Lumen is an overlay, not a shell replacement |

---

## Summary of Changes vs Lumen 0.2.1

| Area | Lumen 0.2.1 | Lumen+ |
|------|-------------|--------|
| Idle pill | Hides off-screen | Always visible with clock + status |
| Volume / brightness | Not present | HUD peek cards (event-driven) |
| Battery | Not present | Idle pill icon + full card |
| Wi-Fi / Bluetooth | Not present | Idle pill icons |
| Clipboard | Not present | 20-entry lazy module |
| Calendar | Not present | 3-event lazy module |
| CPU / RAM | Not present | Rate-limited lazy module |
| File shelf | Not present | Drag-drop lazy module |
| Weather | Not present | Opt-in lazy module |
| Developer tools | Not present | Opt-in module set |
| Settings UI | Not present | Pure Slint settings panel |
| Config file | Not present | JSON `%APPDATA%\LumenPlus\config.json` |
| State machine | Implicit | Explicit `IslandState` FSM |
| Event types | 4 events | ~20 typed events |
| Codebase | 2 crates | 2 crates + modular service directories |

---

> **Next step**: Review and approve this plan. Once approved, Phase 0 begins — fork, rename, set up the skeleton structure, and initialize CI. No feature code will be written until this plan is approved.

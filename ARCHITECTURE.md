# Lumen+ Architecture

## Data Flow

```
Windows API callback
       ↓
 CoreEvent enum
       ↓
 EventSender (crossbeam MPMC)
       ↓
 StateMachine::process()
       ↓
 sync_shell() → Slint IslandData
       ↓
 Slint renderer
```

## Crates

| Crate | Role |
|-------|------|
| `lumen-core` | Platform events, runtime state, config, cache |
| `lumen` (ui/) | Slint UI, state machine, window management |

## State Machine States

```
Hidden → Idle → Peek → Expanding → Expanded → Collapsing → Idle
```

- **Hidden**: fullscreen app in foreground
- **Idle**: slim pill, clock + status icons
- **Peek**: event arrived, auto-dismisses in 4s
- **Expanding**: animation in progress
- **Expanded**: user is interacting with content panel
- **Collapsing**: returning to Idle

## Event Tiers

- **Tier 1** (always-active): media, notifications, volume, brightness, battery, wifi, bluetooth, mic/camera, hotkey, fullscreen
- **Tier 2** (lazy, init on first event): clipboard, calendar, system stats, network, file shelf, weather
- **Tier 3** (opt-in dev modules): GitHub, build status, pomodoro

## Performance Rules

1. No `loop { sleep(); poll() }` — use Windows callbacks/events
2. Lazy init: every Tier 2/3 module starts `None`, created on first event
3. Hard caps: clipboard max 20 entries, images resized to 256×256
4. System polling: 0 when hidden, 5s collapsed, 250ms expanded
5. WASAPI capture: only while audio visualizer is visible
6. Webcam: `MediaCapture` only while webcam panel is open

## Adding a New Feature

1. Add payload struct(s) to `core/src/events.rs`
2. Add variant to `CoreEvent` enum
3. Create `core/src/services/<feature>.rs` with Windows API integration
4. Handle the event in `ui/src/state_machine.rs::process()`
5. Add Slint layout `ui/ui/layouts/<Feature>.slint`
6. Add config flag to `LumenConfig` in `core/src/config.rs`
7. Wire through `ui/src/app.rs::sync_shell()`

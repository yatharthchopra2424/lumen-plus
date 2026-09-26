//! Central Island State Machine for Lumen+.
//!
//! All events flow through here. No feature module writes to the UI directly.
//! The SM produces a `UiModel` which `app.rs` pushes into the Slint event loop.

use std::time::{Duration, Instant};

use lumen_core::{
    BatteryState, BluetoothState, BrightnessState, CoreEvent, MediaState,
    NotificationState, VolumeState, WifiState,
};

// ---------------------------------------------------------------------------
// Island content discriminant
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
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

// ---------------------------------------------------------------------------
// Island states
// ---------------------------------------------------------------------------

/// How long a Peek auto-dismisses without interaction.
const PEEK_TTL: Duration = Duration::from_secs(4);

#[derive(Debug, Clone)]
pub enum IslandState {
    /// Hidden above the screen (fullscreen app detected).
    Hidden,
    /// Slim pill visible, no active content panel.
    Idle,
    /// Event just arrived — pill is peeking. Auto-dismisses after PEEK_TTL.
    Peek {
        content: IslandContent,
        expires_at: Instant,
    },
    /// Animating from Peek → Expanded.
    Expanding { content: IslandContent },
    /// Fully expanded, user is interacting.
    Expanded { content: IslandContent },
    /// Animating from Expanded → Idle.
    Collapsing,
}

impl IslandState {
    pub fn is_visible(&self) -> bool {
        !matches!(self, IslandState::Hidden)
    }

    pub fn active_content(&self) -> Option<&IslandContent> {
        match self {
            IslandState::Peek { content, .. }
            | IslandState::Expanding { content }
            | IslandState::Expanded { content } => Some(content),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Minimal UI model pushed to Slint on each transition
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct UiSystemStatus {
    pub battery_percent: u8,
    pub battery_charging: bool,
    pub wifi_connected: bool,
    pub wifi_ssid: String,
    pub bluetooth_enabled: bool,
    pub volume_level: f32,
}

// ---------------------------------------------------------------------------
// State machine
// ---------------------------------------------------------------------------

pub struct StateMachine {
    state: IslandState,

    // Cached system status for idle notch
    pub system_status: UiSystemStatus,

    // Last media / notification for peek cards
    pub last_media: Option<MediaState>,
    pub last_notification: Option<NotificationState>,
    pub last_volume: Option<VolumeState>,
    pub last_brightness: Option<BrightnessState>,
}

impl StateMachine {
    pub fn new() -> Self {
        Self {
            state: IslandState::Idle,
            system_status: UiSystemStatus::default(),
            last_media: None,
            last_notification: None,
            last_volume: None,
            last_brightness: None,
        }
    }

    pub fn state(&self) -> &IslandState {
        &self.state
    }

    // -----------------------------------------------------------------------
    // Transitions driven by CoreEvents
    // -----------------------------------------------------------------------

    /// Process an incoming event and potentially transition state.
    /// Returns `true` if a UI repaint is needed.
    pub fn process(&mut self, event: CoreEvent) -> bool {
        match event {
            // --- Fullscreen: hide / restore ---
            CoreEvent::FullscreenChanged(true) => {
                self.state = IslandState::Hidden;
                return true;
            }
            CoreEvent::FullscreenChanged(false) => {
                if matches!(self.state, IslandState::Hidden) {
                    self.state = IslandState::Idle;
                    return true;
                }
            }

            // --- Media ---
            CoreEvent::MediaStarted(ms) | CoreEvent::TrackChanged(ms) => {
                self.last_media = Some(ms);
                self.peek(IslandContent::Media);
                return true;
            }
            CoreEvent::MediaStopped => {
                self.last_media = None;
                self.maybe_collapse();
                return true;
            }

            // --- Notifications ---
            CoreEvent::NotificationReceived(ns) => {
                self.last_notification = Some(ns);
                self.peek(IslandContent::Notification);
                return true;
            }

            // --- Volume HUD ---
            CoreEvent::VolumeChanged(vs) => {
                self.system_status.volume_level = vs.level;
                self.last_volume = Some(vs);
                self.peek(IslandContent::VolumeHud);
                return true;
            }

            // --- Brightness HUD ---
            CoreEvent::BrightnessChanged(bs) => {
                self.last_brightness = Some(bs);
                self.peek(IslandContent::BrightnessHud);
                return true;
            }

            // --- System status (idle notch update, no state transition) ---
            CoreEvent::BatteryChanged(BatteryState { percent, charging, .. }) => {
                self.system_status.battery_percent = percent;
                self.system_status.battery_charging = charging;
                return true; // repaint idle notch
            }
            CoreEvent::WifiChanged(WifiState { connected, ssid, .. }) => {
                self.system_status.wifi_connected = connected;
                self.system_status.wifi_ssid = ssid.unwrap_or_default();
                return true;
            }
            CoreEvent::BluetoothChanged(BluetoothState { enabled, .. }) => {
                self.system_status.bluetooth_enabled = enabled;
                return true;
            }

            // --- Privacy indicators (no state change, just status) ---
            CoreEvent::MicrophoneActive | CoreEvent::MicrophoneInactive
            | CoreEvent::CameraActive | CoreEvent::CameraInactive => {
                return true;
            }

            // --- Hotkey: toggle expanded/idle ---
            CoreEvent::HotkeyPressed => {
                match &self.state {
                    IslandState::Idle | IslandState::Peek { .. } => {
                        // Expand to the most relevant content
                        let content = self.best_content();
                        self.state = IslandState::Expanding { content };
                    }
                    IslandState::Expanded { .. } | IslandState::Expanding { .. } => {
                        self.state = IslandState::Collapsing;
                    }
                    _ => {}
                }
                return true;
            }

            // --- Lazy Tier 2 events ---
            CoreEvent::ClipboardChanged(_) => {
                self.peek(IslandContent::Clipboard);
                return true;
            }
            CoreEvent::FileDropped(_) => {
                self.peek(IslandContent::FileShelf);
                return true;
            }

            // Tier 3
            CoreEvent::GithubNotification(_) | CoreEvent::BuildCompleted(_) => {
                self.peek(IslandContent::Developer);
                return true;
            }

            // Background ticks (system/network stats) — just update data, no state change
            CoreEvent::SystemUpdated(_) | CoreEvent::NetworkUpdated(_)
            | CoreEvent::CalendarUpdated(_) | CoreEvent::WeatherUpdated(_)
            | CoreEvent::PomodoroTick(_) | CoreEvent::Arbitrary => {
                return false; // caller updates RuntimeState separately
            }
        }

        false
    }

    // -----------------------------------------------------------------------
    // UI interaction events (called from Slint callbacks via app.rs)
    // -----------------------------------------------------------------------

    pub fn on_hover(&mut self) {
        if let IslandState::Peek { content, .. } = self.state.clone() {
            self.state = IslandState::Expanding { content };
        }
    }

    pub fn on_focus_lost(&mut self) {
        if matches!(self.state, IslandState::Expanded { .. }) {
            self.state = IslandState::Collapsing;
        }
    }

    pub fn on_expand_done(&mut self) {
        if let IslandState::Expanding { content } = self.state.clone() {
            self.state = IslandState::Expanded { content };
        }
    }

    pub fn on_collapse_done(&mut self) {
        if matches!(self.state, IslandState::Collapsing) {
            self.state = IslandState::Idle;
        }
    }

    // -----------------------------------------------------------------------
    // Peek TTL check — call from a periodic Slint Timer (250ms)
    // -----------------------------------------------------------------------

    /// Returns true if state changed (repaint needed).
    pub fn tick_peek_ttl(&mut self) -> bool {
        if let IslandState::Peek { expires_at, .. } = self.state {
            if Instant::now() >= expires_at {
                self.state = IslandState::Idle;
                return true;
            }
        }
        false
    }

    // -----------------------------------------------------------------------
    // Internal helpers
    // -----------------------------------------------------------------------

    fn peek(&mut self, content: IslandContent) {
        if matches!(self.state, IslandState::Hidden) {
            return; // don't interrupt hidden state
        }
        // Already expanded into the same content? Don't interrupt.
        if let IslandState::Expanded { content: ref c } = self.state {
            if c == &content {
                return;
            }
        }
        self.state = IslandState::Peek {
            content,
            expires_at: Instant::now() + PEEK_TTL,
        };
    }

    fn maybe_collapse(&mut self) {
        if let IslandState::Expanded { content: IslandContent::Media } = self.state {
            self.state = IslandState::Collapsing;
        } else if let IslandState::Peek { content: IslandContent::Media, .. } = self.state {
            self.state = IslandState::Idle;
        }
    }

    fn best_content(&self) -> IslandContent {
        if self.last_media.is_some() {
            IslandContent::Media
        } else if self.last_notification.is_some() {
            IslandContent::Notification
        } else {
            IslandContent::System
        }
    }
}

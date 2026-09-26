use std::{path::PathBuf, time::SystemTime};

// ---------------------------------------------------------------------------
// Existing event structs (unchanged from Lumen 0.2.1)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct NotificationState {
    pub id: u64,

    pub app_name: String,
    pub app_icon: Option<String>,

    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct MediaState {
    pub synced_at: SystemTime,

    pub app_name: String,

    pub title: String,
    pub artist: String,
    pub album: String,

    pub album_art: Option<String>,

    pub duration_ms: u64,
    pub position_ms: u64,

    pub playing: bool,

    pub app_icon: Option<String>,
}

impl MediaState {
    pub fn current_position_ms(&self) -> u64 {
        if !self.playing {
            return self.position_ms;
        }

        match SystemTime::now().duration_since(self.synced_at) {
            Ok(elapsed) => {
                let local_elapsed_ms = elapsed.as_millis() as u64;
                (self.position_ms + local_elapsed_ms).min(self.duration_ms)
            }
            Err(_) => self.position_ms,
        }
    }
}

impl PartialEq for MediaState {
    fn eq(&self, other: &Self) -> bool {
        self.app_name == other.app_name
            && self.title == other.title
            && self.artist == other.artist
            && self.album == other.album
            && self.album_art == other.album_art
            && self.duration_ms == other.duration_ms
            && self.playing == other.playing
            && self.app_icon == other.app_icon
            && self.position_ms.abs_diff(other.position_ms) < 15
    }

    fn ne(&self, other: &Self) -> bool {
        !self.eq(other)
    }
}

// ---------------------------------------------------------------------------
// Lumen+ new event payloads (Tier 1)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct VolumeState {
    /// 0.0 – 1.0
    pub level: f32,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BrightnessState {
    /// 0 – 100
    pub level: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatteryState {
    /// 0 – 100
    pub percent: u8,
    pub charging: bool,
    pub on_battery: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WifiState {
    pub connected: bool,
    pub ssid: Option<String>,
    /// Signal strength 0–100
    pub signal: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BluetoothState {
    pub enabled: bool,
    /// Number of connected devices
    pub device_count: u32,
}

// ---------------------------------------------------------------------------
// Lumen+ new event payloads (Tier 2 — lazy modules)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum ClipboardKind {
    Text,
    Image,
    FilePath,
}

#[derive(Debug, Clone)]
pub struct ClipboardEntry {
    pub kind: ClipboardKind,
    pub text: Option<String>,
    /// JPEG thumbnail bytes, max 256x256
    pub image_thumb: Option<Vec<u8>>,
    pub file_path: Option<PathBuf>,
    pub created_at: SystemTime,
}

/// Hard cap enforced at event ingestion time
pub const MAX_CLIPBOARD_ITEMS: usize = 20;

#[derive(Debug, Clone)]
pub struct CalendarEvent {
    pub title: String,
    pub start: SystemTime,
    pub end: Option<SystemTime>,
    pub location: Option<String>,
    pub calendar_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SystemSnapshot {
    /// CPU % usage 0.0–100.0
    pub cpu_percent: f32,
    /// RAM used in bytes
    pub ram_used: u64,
    /// RAM total in bytes
    pub ram_total: u64,
}

#[derive(Debug, Clone)]
pub struct NetworkSnapshot {
    /// Download bytes/sec
    pub rx_bps: u64,
    /// Upload bytes/sec
    pub tx_bps: u64,
}

#[derive(Debug, Clone)]
pub struct WeatherSnapshot {
    pub location: String,
    pub temp_c: f32,
    pub description: String,
    /// Icon code / emoji
    pub icon: String,
    pub fetched_at: SystemTime,
}

// ---------------------------------------------------------------------------
// Lumen+ new event payloads (Tier 3 — developer modules)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct GithubEvent {
    pub repo: String,
    pub kind: String,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BuildStatus {
    Success,
    Failed,
    Running,
}

#[derive(Debug, Clone)]
pub struct BuildResult {
    pub project: String,
    pub status: BuildStatus,
    pub tests_passed: Option<u32>,
    pub tests_failed: Option<u32>,
    pub duration_secs: u64,
}

// ---------------------------------------------------------------------------
// Central CoreEvent enum — all events flow through this
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub enum CoreEvent {
    // --- Existing (Tier 1 core, already in Lumen 0.2.1) ---
    MediaStarted(MediaState),
    MediaStopped,
    TrackChanged(MediaState),

    NotificationReceived(NotificationState),

    MicrophoneActive,
    MicrophoneInactive,

    CameraActive,
    CameraInactive,

    Arbitrary,

    // --- New Tier 1: system HUD events ---
    VolumeChanged(VolumeState),
    BrightnessChanged(BrightnessState),
    BatteryChanged(BatteryState),
    WifiChanged(WifiState),
    BluetoothChanged(BluetoothState),
    HotkeyPressed,
    FullscreenChanged(bool),

    // --- New Tier 2: lazy module events ---
    ClipboardChanged(ClipboardEntry),
    CalendarUpdated(Vec<CalendarEvent>),
    SystemUpdated(SystemSnapshot),
    NetworkUpdated(NetworkSnapshot),
    FileDropped(PathBuf),
    WeatherUpdated(WeatherSnapshot),

    // --- New Tier 3: developer module events ---
    GithubNotification(GithubEvent),
    BuildCompleted(BuildResult),
    PomodoroTick(u32),
}

//! Lumen+ configuration — loaded from %APPDATA%\LumenPlus\config.json.
//! On first run, if no file exists, defaults are written to disk.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Config schema
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    System,
    Dark,
    Light,
}

impl Default for Theme {
    fn default() -> Self {
        Theme::System
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Animation {
    Spring,
    Ease,
    Linear,
}

impl Default for Animation {
    fn default() -> Self {
        Animation::Spring
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    Hover,
    Click,
}

impl Default for Trigger {
    fn default() -> Self {
        Trigger::Hover
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LumenConfig {
    // --- Appearance ---
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub animation: Animation,
    #[serde(default)]
    pub trigger: Trigger,

    // --- Idle notch ---
    #[serde(default = "default_true")]
    pub idle_notch: bool,
    #[serde(default = "default_true")]
    pub idle_clock: bool,
    #[serde(default = "default_true")]
    pub idle_battery: bool,
    #[serde(default = "default_true")]
    pub idle_wifi: bool,
    #[serde(default)]
    pub idle_bluetooth: bool,
    #[serde(default = "default_true")]
    pub idle_assistant: bool,

    // --- Tier 1 always-on features ---
    #[serde(default = "default_true")]
    pub show_media: bool,
    #[serde(default = "default_true")]
    pub show_notifications: bool,
    #[serde(default = "default_true")]
    pub show_volume_hud: bool,
    #[serde(default = "default_true")]
    pub show_brightness_hud: bool,

    // --- Tier 2 lazy modules ---
    #[serde(default = "default_true")]
    pub show_clipboard: bool,
    #[serde(default = "u20")]
    pub clipboard_limit: usize,

    #[serde(default = "default_true")]
    pub show_calendar: bool,
    #[serde(default = "u300")]
    pub calendar_ttl_secs: u64,

    #[serde(default = "default_true")]
    pub show_system_stats: bool,
    #[serde(default = "u5")]
    pub system_poll_collapsed_secs: u64,
    #[serde(default = "u250")]
    pub system_poll_expanded_ms: u64,

    #[serde(default = "default_true")]
    pub show_network: bool,
    #[serde(default = "default_true")]
    pub show_file_shelf: bool,

    #[serde(default)]
    pub show_weather: bool,
    #[serde(default)]
    pub weather_location: String,
    #[serde(default = "u1800")]
    pub weather_ttl_secs: u64,

    #[serde(default)]
    pub show_webcam: bool,

    // --- Tier 3 developer modules ---
    #[serde(default)]
    pub show_developer: bool,

    // --- AI task organizer (NVIDIA NIM). Not a background service: only called when
    // the user pastes text and asks for it. ---
    #[serde(default)]
    pub nvidia_api_key: String,
    #[serde(default = "default_nvidia_model")]
    pub nvidia_model: String,

    // --- System ---
    #[serde(default = "default_true")]
    pub auto_hide_fullscreen: bool,
    #[serde(default = "default_hotkey")]
    pub global_hotkey: String,
    #[serde(default = "default_true")]
    pub startup: bool,
}

impl Default for LumenConfig {
    fn default() -> Self {
        serde_json::from_str("{}").expect("default config must deserialize")
    }
}

// --- serde default helpers ---
fn default_true() -> bool { true }
fn u20() -> usize { 20 }
fn u300() -> u64 { 300 }
fn u5() -> u64 { 5 }
fn u250() -> u64 { 250 }
fn u1800() -> u64 { 1800 }
fn default_hotkey() -> String { "Win+Shift+I".to_string() }
fn default_nvidia_model() -> String { "nvidia/nemotron-3-super-120b-a12b".to_string() }

// ---------------------------------------------------------------------------
// Load / save
// ---------------------------------------------------------------------------

/// Returns the path to `%APPDATA%\LumenPlus\config.json`.
pub fn config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("LumenPlus")
        .join("config.json")
}

/// Load config from disk, writing defaults if the file does not exist.
pub fn load_or_default() -> LumenConfig {
    let path = config_path();
    match try_load(&path) {
        Ok(cfg) => cfg,
        Err(_) => {
            let cfg = LumenConfig::default();
            let _ = save(&cfg);
            cfg
        }
    }
}

fn try_load(path: &Path) -> anyhow::Result<LumenConfig> {
    let text = fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

/// Persist config to disk.
pub fn save(cfg: &LumenConfig) -> anyhow::Result<()> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(cfg)?;
    fs::write(path, text)?;
    Ok(())
}

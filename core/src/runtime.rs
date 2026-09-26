use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, RwLock, atomic::AtomicBool},
    time::SystemTime,
};

use crate::{
    MediaState, NotificationState,
    BatteryState, BluetoothState, BrightnessState, VolumeState, WifiState,
    CalendarEvent, ClipboardEntry, NetworkSnapshot, SystemSnapshot, WeatherSnapshot,
    MAX_CLIPBOARD_ITEMS,
};

pub struct RuntimeState {
    // ---- Tier 1: always-active (from Lumen 0.2.1) ----
    pub media: Arc<RwLock<Option<MediaState>>>,
    pub notifications: Arc<Mutex<VecDeque<NotificationState>>>,
    pub mic: AtomicBool,
    pub camera: AtomicBool,
    pub spectrum: Arc<RwLock<[f32; 24]>>,

    // ---- Tier 1: new system state ----
    pub volume: Arc<RwLock<Option<VolumeState>>>,
    pub brightness: Arc<RwLock<Option<BrightnessState>>>,
    pub battery: Arc<RwLock<Option<BatteryState>>>,
    pub wifi: Arc<RwLock<Option<WifiState>>>,
    pub bluetooth: Arc<RwLock<Option<BluetoothState>>>,
    pub fullscreen: AtomicBool,

    // ---- Tier 2: lazy module state (None until module first fires) ----
    /// Hard cap: MAX_CLIPBOARD_ITEMS entries
    pub clipboard: Arc<Mutex<VecDeque<ClipboardEntry>>>,
    /// Cached agenda, refreshed on open or TTL expiry
    pub calendar: Arc<RwLock<Option<(Vec<CalendarEvent>, SystemTime)>>>,
    /// System stats snapshot
    pub system: Arc<RwLock<Option<SystemSnapshot>>>,
    /// Network speed snapshot
    pub network: Arc<RwLock<Option<NetworkSnapshot>>>,
    /// Weather snapshot with TTL tracking
    pub weather: Arc<RwLock<Option<WeatherSnapshot>>>,
}

impl RuntimeState {
    pub fn new() -> Self {
        Self {
            // Tier 1 existing
            media: Arc::new(RwLock::new(None)),
            notifications: Arc::new(Mutex::new(VecDeque::new())),
            mic: AtomicBool::new(false),
            camera: AtomicBool::new(false),
            spectrum: Arc::new(RwLock::new([0.0; 24])),

            // Tier 1 new
            volume: Arc::new(RwLock::new(None)),
            brightness: Arc::new(RwLock::new(None)),
            battery: Arc::new(RwLock::new(None)),
            wifi: Arc::new(RwLock::new(None)),
            bluetooth: Arc::new(RwLock::new(None)),
            fullscreen: AtomicBool::new(false),

            // Tier 2 lazy
            clipboard: Arc::new(Mutex::new(VecDeque::with_capacity(MAX_CLIPBOARD_ITEMS))),
            calendar: Arc::new(RwLock::new(None)),
            system: Arc::new(RwLock::new(None)),
            network: Arc::new(RwLock::new(None)),
            weather: Arc::new(RwLock::new(None)),
        }
    }

    /// Push a clipboard entry, evicting the oldest when over cap.
    pub fn push_clipboard(&self, entry: ClipboardEntry) {
        let mut q = self.clipboard.lock().unwrap();
        if q.len() >= MAX_CLIPBOARD_ITEMS {
            q.pop_back();
        }
        q.push_front(entry);
    }
}

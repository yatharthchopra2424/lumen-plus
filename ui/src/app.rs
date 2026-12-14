use std::{
    sync::{Arc, Mutex},
    time::SystemTime,
};

use anyhow::{Result, anyhow};
use lumen_core::{CoreEvent, IslandCore, LumenConfig, RuntimeState, load_config, save_config};
use slint::{ComponentHandle, Weak};

use crate::{
    Assets, IslandContent, IslandData, Shell,
    VolumeState as SlintVolumeState,
    BatteryState as SlintBatteryState,
    WifiState as SlintWifiState,
    BluetoothState as SlintBluetoothState,
    SystemState as SlintSystemState,
    SettingsState as SlintSettingsState,
    ClipItem as SlintClipItem,
    TaskItem as SlintTaskItem,
    NotifItem as SlintNotifItem,
    ChatMessage as SlintChatMessage,
    state::{ContentState, IslandState},
    sync::{media_to_slint, notification_to_slint},
};

#[derive(Clone)]
pub struct Lumen {
    state: Arc<Mutex<IslandState>>,
    shell: Option<Weak<Shell>>,
    core: Arc<IslandCore>,
    config: Arc<Mutex<LumenConfig>>,
    /// (text, done, day-label — "" if unscheduled)
    tasks: Arc<Mutex<Vec<(String, bool, String)>>>,
    notif_hist: Arc<Mutex<Vec<(lumen_core::NotificationState, SystemTime)>>>,
    /// In-memory only — not written to disk, so a screenshot never lingers on the machine
    /// after the app closes.
    chat_history: Arc<Mutex<Vec<lumen_core::ChatTurn>>>,
    chat_display: Arc<Mutex<Vec<(bool, String, bool)>>>,
}

impl Lumen {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(IslandState::new())),
            shell: None,
            core: Arc::new(IslandCore::new()),
            config: Arc::new(Mutex::new(load_config())),
            tasks: Arc::new(Mutex::new(load_tasks())),
            notif_hist: Arc::new(Mutex::new(Vec::new())),
            chat_history: Arc::new(Mutex::new(Vec::new())),
            chat_display: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn start(&mut self, shell: &Shell) -> Result<()> {
        self.attach_shell(shell);
        self.attach_core();

        self.attach_tick();
        self.attach_actions();
        self.attach_clock();
        self.push_settings();
        if let Ok(tab) = std::env::var("LUMEN_PREVIEW") {
            if let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) {
                shell.global::<IslandData>().set_active_tab(tab.into());
            }
            self.set_expanded(true);
        }
        self.push_tasks();
        self.push_clip();
        self.push_notifs();

        self.core.start();

        self.dispatch();

        if let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) {
            shell.run()?;
            return Ok(());
        }

        Err(anyhow!("No shell attached"))
    }

    fn attach_shell(&mut self, shell: &Shell) {
        self.shell = Some(shell.as_weak());
    }

    fn attach_core(&self) {
        let rx = self.core.subscribe();
        let lumen = self.clone();

        std::thread::spawn(move || {
            while let Ok(event) = rx.recv() {
                let lumen = lumen.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    lumen.on_core_event(event);
                });
            }
        });
    }

    fn on_core_event(&self, event: CoreEvent) {
        match event {
            CoreEvent::VolumeChanged(v) => {
                if let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) {
                    shell.global::<IslandData>().set_volume(SlintVolumeState {
                        level: v.level,
                        muted: v.muted,
                    });
                }
                let is_expanded = self.state.lock().unwrap().expanded;
                if !is_expanded && self.config.lock().unwrap().show_volume_hud {
                    self.set_content(ContentState::VolumeHud(v));
                    self.sync_shell();
                }
            }
            CoreEvent::BrightnessChanged(b) => {
                if let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) {
                    shell.global::<IslandData>().set_brightness_level(b.level as f32);
                }
                let is_expanded = self.state.lock().unwrap().expanded;
                if !is_expanded && self.config.lock().unwrap().show_brightness_hud {
                    self.set_content(ContentState::BrightnessHud(b));
                    self.sync_shell();
                }
            }
            CoreEvent::HotkeyPressed => {
                let current_expanded = self.state.lock().unwrap().expanded;
                self.set_expanded(!current_expanded);
                self.sync_shell();
            }
            CoreEvent::NotificationReceived(n) => {
                // Auto-dismiss the popup after 5s (history keeps it in the panel).
                let id = n.id;
                let lumen = self.clone();
                slint::Timer::single_shot(std::time::Duration::from_secs(5), move || {
                    lumen.core.dismiss_notification(id);
                });
                {
                    let mut h = self.notif_hist.lock().unwrap();
                    h.insert(0, (n, SystemTime::now()));
                    h.truncate(20);
                }
                self.push_notifs();
                self.dispatch();
            }
            CoreEvent::ClipboardChanged(entry) => {
                self.push_clip();
                if let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) {
                    if let Some(text) = entry.text {
                        shell.global::<IslandData>().set_clipboard_preview(text.into());
                    }
                    let _ = &shell;
                }
            }
            CoreEvent::BatteryChanged(b) => {
                if let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) {
                    shell.global::<IslandData>().set_battery(SlintBatteryState {
                        percent: b.percent as i32,
                        charging: b.charging,
                        on_battery: b.on_battery,
                    });
                }
                self.sync_shell();
            }
            CoreEvent::WifiChanged(w) => {
                if let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) {
                    shell.global::<IslandData>().set_wifi(SlintWifiState {
                        connected: w.connected,
                        ssid: w.ssid.unwrap_or_default().into(),
                        signal: w.signal as i32,
                    });
                }
                self.sync_shell();
            }
            CoreEvent::BluetoothChanged(bt) => {
                if let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) {
                    shell.global::<IslandData>().set_bluetooth(SlintBluetoothState {
                        enabled: bt.enabled,
                        device_count: bt.device_count as i32,
                    });
                }
                self.sync_shell();
            }
            CoreEvent::SystemUpdated(s) => {
                if let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) {
                    let gb = 1024.0 * 1024.0 * 1024.0;
                    let prev = shell.global::<IslandData>().get_system();
                    shell.global::<IslandData>().set_system(SlintSystemState {
                        cpu_percent: s.cpu_percent,
                        ram_used_gb: s.ram_used as f32 / gb,
                        ram_total_gb: s.ram_total as f32 / gb,
                        rx_mbps: prev.rx_mbps,
                        tx_mbps: prev.tx_mbps,
                    });
                }
            }
            CoreEvent::NetworkUpdated(n) => {
                if let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) {
                    let prev = shell.global::<IslandData>().get_system();
                    shell.global::<IslandData>().set_system(SlintSystemState {
                        cpu_percent: prev.cpu_percent,
                        ram_used_gb: prev.ram_used_gb,
                        ram_total_gb: prev.ram_total_gb,
                        rx_mbps: (n.rx_bps as f32) / (1024.0 * 1024.0),
                        tx_mbps: (n.tx_bps as f32) / (1024.0 * 1024.0),
                    });
                }
            }
            _ => {
                self.dispatch();
            }
        }
    }

    pub fn state(&self) -> Arc<Mutex<IslandState>> {
        self.state.clone()
    }

    pub fn runtime(&self) -> Arc<RuntimeState> {
        self.core.runtime()
    }

    pub fn dispatch(&self) {
        self.refresh_content();
        self.sync_shell();
    }

    fn refresh_content(&self) {
        let runtime = self.runtime();

        self.set_mic(runtime.mic.load(std::sync::atomic::Ordering::Relaxed));
        self.set_camera(runtime.camera.load(std::sync::atomic::Ordering::Relaxed));

        // Priority: Notification > Media > Keep existing HUD if visible > Idle
        let (show_notif, show_media) = {
            let c = self.config.lock().unwrap();
            (c.show_notifications, c.show_media)
        };
        if let Some(notification) = runtime.notifications.lock().unwrap().front().cloned().filter(|_| show_notif) {
            self.set_content(ContentState::Notification(notification));
            return;
        }

        if let Some(media) = runtime.media.read().unwrap().as_ref().cloned() {
            if media.playing && show_media {
                self.set_content(ContentState::Media(media));
                return;
            }
        }

        let current = self.state.lock().unwrap().content.clone();
        match current {
            ContentState::VolumeHud(_) | ContentState::BrightnessHud(_) => {
                // Keep showing until timer clears it
            }
            _ => {
                self.set_content(ContentState::Idle);
            }
        }
    }

    fn sync_shell(&self) {
        if let Some(shell) = &self.shell.as_ref().and_then(|s| s.upgrade()) {
            let state = self.state.lock().unwrap();

            let content = state.content.clone();
            let bounds = state.bounds();
            let mic = state.mic;
            let camera = state.camera;
            let expanded = state.expanded;

            drop(state);

            let global = shell.global::<IslandData>();
            let runtime = self.runtime();

            global.set_expanded(expanded);
            global.set_mic(mic);
            global.set_camera(camera);

            let assets = shell.global::<Assets>();

            // Sync system properties
            if let Some(v) = runtime.volume.read().unwrap().as_ref() {
                global.set_volume(SlintVolumeState {
                    level: v.level,
                    muted: v.muted,
                });
            }
            if let Some(b) = runtime.battery.read().unwrap().as_ref() {
                global.set_battery(SlintBatteryState {
                    percent: b.percent as i32,
                    charging: b.charging,
                    on_battery: b.on_battery,
                });
            }
            if let Some(w) = runtime.wifi.read().unwrap().as_ref() {
                global.set_wifi(SlintWifiState {
                    connected: w.connected,
                    ssid: w.ssid.clone().unwrap_or_default().into(),
                    signal: w.signal as i32,
                });
            }
            if let Some(bt) = runtime.bluetooth.read().unwrap().as_ref() {
                global.set_bluetooth(SlintBluetoothState {
                    enabled: bt.enabled,
                    device_count: bt.device_count as i32,
                });
            }
            if let Some(b) = runtime.brightness.read().unwrap().as_ref() {
                global.set_brightness_level(b.level as f32);
            }
            if let Some(s) = runtime.system.read().unwrap().as_ref() {
                let gb = 1024.0 * 1024.0 * 1024.0;
                let prev = global.get_system();
                global.set_system(SlintSystemState {
                    cpu_percent: s.cpu_percent,
                    ram_used_gb: s.ram_used as f32 / gb,
                    ram_total_gb: s.ram_total as f32 / gb,
                    rx_mbps: prev.rx_mbps,
                    tx_mbps: prev.tx_mbps,
                });
            }

            // Route active content
            match &content {
                ContentState::Idle => {
                    global.set_content(IslandContent::Idle);
                }
                ContentState::Media(m) => {
                    global.set_media(media_to_slint(
                        m,
                        &assets.get_fallback_app(),
                        &assets.get_fallback_media(),
                    ));
                    global.set_content(IslandContent::Media);
                }
                ContentState::Notification(n) => {
                    global.set_notification(notification_to_slint(n, &assets.get_fallback_app()));
                    global.set_content(IslandContent::Notification);
                }
                ContentState::VolumeHud(_) => {
                    global.set_content(IslandContent::Volume);
                }
                ContentState::BrightnessHud(_) => {
                    global.set_content(IslandContent::Brightness);
                }
                ContentState::Battery(_) => {
                    global.set_content(IslandContent::Battery);
                }
                ContentState::Clipboard => {
                    global.set_content(IslandContent::Clipboard);
                }
                ContentState::System => {
                    global.set_content(IslandContent::System);
                }
                ContentState::Developer => {
                    global.set_content(IslandContent::Developer);
                }
            }

            shell.set_island_width(bounds.width as f32);
            shell.set_island_height(bounds.height as f32);
            shell.set_island_radius(bounds.radius as f32);
            shell.set_island_y(bounds.y as f32);
        }
    }

    fn attach_clock(&self) {
        let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) else {
            return;
        };

        let weak = shell.as_weak();
        let timer = slint::Timer::default();
        timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_secs(10),
            move || {
                if let Some(shell) = weak.upgrade() {
                    let time = format_clock_time();
                    shell.global::<IslandData>().set_clock_time(time.into());
                    set_clock_parts(&shell);
                    shell.global::<IslandData>().set_date_text(format_date().into());
                }
            },
        );

        // Set immediately
        shell.global::<IslandData>().set_clock_time(format_clock_time().into());
        set_clock_parts(&shell);
        shell.global::<IslandData>().set_date_text(format_date().into());

        // Keep timer alive
        std::mem::forget(timer);
    }

    fn attach_tick(&self) {
        let runtime = self.runtime();
        let lumen = self.clone();

        if let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) {
            let weak = shell.as_weak();

            shell.on_tick(move || {
                if crate::platform::OUTSIDE_CLICK.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    lumen.handle_action("expand", "false");
                }
                let Some(shell) = weak.upgrade() else {
                    return;
                };

                let media = { runtime.media.read().unwrap().clone() };

                if let Some(media) = media {
                    if !media.playing {
                        return;
                    }

                    let global = shell.global::<IslandData>();

                    if let Ok(spectrum_lock) = runtime.spectrum.try_read() {
                        let spectrum_slice: slint::ModelRc<f32> = (&spectrum_lock[..]).into();
                        global.set_spectrum(spectrum_slice);
                    }

                    global.set_media_position(media.current_position_ms() as i32);
                };
            });
        }
    }

    fn attach_actions(&self) {
        let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) else {
            return;
        };

        let lumen = self.clone();

        shell.global::<IslandData>().on_action(move |action, payload| {
            lumen.handle_action(&action, &payload);
        });
    }

    fn handle_action(&self, action: &str, payload: &str) {
        match action {
            "expand" => {
                self.set_expanded(payload == "true");
                self.sync_shell();
            }
            "toggle" => {
                self.toggle_setting(payload);
            }
            "open-tab" => {
                if let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) {
                    shell.global::<IslandData>().set_active_tab(payload.into());
                }
            }
            "task-add" => {
                let t = payload.trim();
                if !t.is_empty() {
                    self.tasks.lock().unwrap().push((t.chars().take(80).collect(), false, String::new()));
                    save_tasks(&self.tasks.lock().unwrap());
                    self.push_tasks();
                }
            }
            "task-toggle" | "task-del" => {
                if let Ok(i) = payload.parse::<usize>() {
                    {
                        let mut t = self.tasks.lock().unwrap();
                        if i < t.len() {
                            if action == "task-del" { t.remove(i); } else { t[i].1 = !t[i].1; }
                        }
                        save_tasks(&t);
                    }
                    self.push_tasks();
                }
            }
            "task-clear-done" => {
                {
                    let mut t = self.tasks.lock().unwrap();
                    t.retain(|(_, done, _)| !done);
                    save_tasks(&t);
                }
                self.push_tasks();
            }
            "ai-organize" => self.ai_organize(payload),
            "set-nvidia-key" => {
                {
                    let mut c = self.config.lock().unwrap();
                    c.nvidia_api_key = payload.trim().to_string();
                    let _ = save_config(&c);
                }
                self.push_settings();
            }
            "set-nvidia-model" => {
                {
                    let mut c = self.config.lock().unwrap();
                    let m = payload.trim();
                    if !m.is_empty() {
                        c.nvidia_model = m.to_string();
                        let _ = save_config(&c);
                    }
                }
                self.push_settings();
            }
            "test-nvidia" => self.test_nvidia(),
            "open-speech-settings" => {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("cmd")
                    .args(["/c", "start", "", "ms-settings:privacy-speech"])
                    .creation_flags(0x0800_0000)
                    .spawn();
            }
            "chat-send" => self.chat_send(payload),
            "chat-voice" => self.chat_voice_start(),
            "voice-start" => {
                self.set_expanded(true);
                if let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) {
                    shell.global::<IslandData>().set_active_tab("chat".into());
                }
                self.sync_shell();
                self.chat_voice_start();
            }
            "chat-clear" => {
                self.chat_history.lock().unwrap().clear();
                self.chat_display.lock().unwrap().clear();
                self.push_chat();
            }
            "clip-copy" => {
                if let Ok(i) = payload.parse::<usize>() {
                    let text = self.runtime().clipboard.lock().unwrap().get(i).and_then(|e| e.text.clone());
                    if let Some(t) = text {
                        lumen_core::set_clipboard_text(&t);
                    }
                }
            }
            "clip-clear" => {
                self.runtime().clipboard.lock().unwrap().clear();
                self.push_clip();
            }
            "notif-clear" => {
                self.notif_hist.lock().unwrap().clear();
                self.push_notifs();
            }
            "quick" => run_quick(payload),
            "launch" => {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("cmd")
                    .args(["/c", "start", "", payload])
                    .creation_flags(0x0800_0000)
                    .spawn();
            }
            "reset-idle" => {
                self.set_content(ContentState::Idle);
                self.sync_shell();
            }
            "dismiss-notification" => {
                let Ok(id) = payload.parse::<u64>() else {
                    return;
                };
                self.core.dismiss_notification(id);
            }
            "toggle-playback" => {
                let core = self.core.clone();
                tokio::spawn(async move { let _ = core.toggle_playback().await; });
            }
            "next" => {
                let core = self.core.clone();
                tokio::spawn(async move { let _ = core.next().await; });
            }
            "previous" => {
                let core = self.core.clone();
                tokio::spawn(async move { let _ = core.previous().await; });
            }
            "seek" => {
                let Ok(ms) = payload.parse::<u64>() else {
                    return;
                };
                let core = self.core.clone();
                tokio::spawn(async move { let _ = core.seek(ms).await; });
            }
            _ => {}
        }
    }

    // ---- Widgets data ----

    fn push_tasks(&self) {
        let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) else { return };
        let mut tasks = self.tasks.lock().unwrap().clone();
        // Stable sort so the list reads as a lightweight timeline: Today, Tomorrow, named
        // days, then anything unscheduled — without needing a full calendar widget.
        tasks.sort_by_key(|(_, _, day)| day_rank(day));
        let items: Vec<SlintTaskItem> = tasks
            .iter()
            .map(|(t, d, day)| SlintTaskItem { text: t.as_str().into(), done: *d, day: day.as_str().into() })
            .collect();
        shell.global::<IslandData>().set_tasks(slint::ModelRc::new(slint::VecModel::from(items)));
    }

    fn push_clip(&self) {
        let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) else { return };
        let items: Vec<SlintClipItem> = self
            .runtime()
            .clipboard
            .lock()
            .unwrap()
            .iter()
            .map(|e| {
                let (title, kind) = match (&e.text, &e.file_path) {
                    (Some(t), _) => (t.trim().lines().next().unwrap_or("").chars().take(90).collect::<String>(), "text"),
                    (None, Some(p)) => (p.display().to_string(), "file"),
                    _ => ("Image".to_string(), "image"),
                };
                SlintClipItem { title: title.into(), meta: format!("{kind} · {}", ago(e.created_at)).into() }
            })
            .collect();
        shell.global::<IslandData>().set_clip_list(slint::ModelRc::new(slint::VecModel::from(items)));
    }

    fn push_notifs(&self) {
        let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) else { return };
        let items: Vec<SlintNotifItem> = self
            .notif_hist
            .lock()
            .unwrap()
            .iter()
            .map(|(n, at)| {
                let has_icon = n.app_icon.as_deref().is_some_and(|p| !p.is_empty() && std::path::Path::new(p).exists());
                SlintNotifItem {
                    app: n.app_name.as_str().into(),
                    icon: n.app_icon.as_deref().and_then(|p| slint::Image::load_from_path(std::path::Path::new(p)).ok()).unwrap_or_default(),
                    has_icon,
                    initial: n.app_name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into()).into(),
                    hue: n.app_name.bytes().fold(0u32, |a, b| a.wrapping_add(b as u32)) as i32,
                    title: n.title.as_str().into(),
                    body: n.body.replace('\n', " ").as_str().into(),
                    time: ago(*at).into(),
                }
            })
            .collect();
        shell.global::<IslandData>().set_notif_list(slint::ModelRc::new(slint::VecModel::from(items)));
    }

    // ---- Settings ----

    fn toggle_setting(&self, key: &str) {
        {
            let mut c = self.config.lock().unwrap();
            match key {
                "idle_clock" => c.idle_clock = !c.idle_clock,
                "idle_battery" => c.idle_battery = !c.idle_battery,
                "idle_wifi" => c.idle_wifi = !c.idle_wifi,
                "idle_bluetooth" => c.idle_bluetooth = !c.idle_bluetooth,
                "idle_assistant" => c.idle_assistant = !c.idle_assistant,
                "show_media" => c.show_media = !c.show_media,
                "show_notifications" => c.show_notifications = !c.show_notifications,
                "show_volume_hud" => c.show_volume_hud = !c.show_volume_hud,
                "show_brightness_hud" => c.show_brightness_hud = !c.show_brightness_hud,
                "show_clipboard" => c.show_clipboard = !c.show_clipboard,
                "show_system_stats" => c.show_system_stats = !c.show_system_stats,
                "show_developer" => c.show_developer = !c.show_developer,
                "auto_hide_fullscreen" => c.auto_hide_fullscreen = !c.auto_hide_fullscreen,
                "startup" => {
                    c.startup = !c.startup;
                    set_run_at_startup(c.startup);
                }
                "trigger_click" => {
                    c.trigger = match c.trigger {
                        lumen_core::Trigger::Click => lumen_core::Trigger::Hover,
                        _ => lumen_core::Trigger::Click,
                    }
                }
                _ => return,
            }
            let _ = save_config(&c);
        }
        self.push_settings();
        self.dispatch();
    }

    fn push_settings(&self) {
        let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) else { return };
        let c = self.config.lock().unwrap();
        shell.global::<IslandData>().set_settings(SlintSettingsState {
            idle_clock: c.idle_clock,
            idle_battery: c.idle_battery,
            idle_wifi: c.idle_wifi,
            idle_bluetooth: c.idle_bluetooth,
            idle_assistant: c.idle_assistant,
            show_media: c.show_media,
            show_notifications: c.show_notifications,
            show_volume_hud: c.show_volume_hud,
            show_brightness_hud: c.show_brightness_hud,
            show_clipboard: c.show_clipboard,
            show_system_stats: c.show_system_stats,
            show_developer: c.show_developer,
            auto_hide_fullscreen: c.auto_hide_fullscreen,
            startup: c.startup,
            trigger_click: matches!(c.trigger, lumen_core::Trigger::Click),
            nvidia_api_key: c.nvidia_api_key.as_str().into(),
            nvidia_model: c.nvidia_model.as_str().into(),
        });
    }

    /// Runs only when the user pastes text and asks for it: no thread, no timer, and no
    /// network call exists until this fires. Idle cost is zero.
    fn ai_organize(&self, input: &str) {
        let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) else { return };
        let g = shell.global::<IslandData>();
        g.set_ai_busy(true);
        g.set_ai_error("".into());

        let (api_key, model) = {
            let c = self.config.lock().unwrap();
            (c.nvidia_api_key.clone(), c.nvidia_model.clone())
        };
        let input = input.to_string();
        let lumen = self.clone();

        std::thread::spawn(move || {
            let result = lumen_core::ai_organize(&api_key, &model, &input);
            let _ = slint::invoke_from_event_loop(move || {
                lumen.on_ai_result(result);
            });
        });
    }

    fn on_ai_result(&self, result: Result<Vec<lumen_core::AiTask>, String>) {
        let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) else { return };
        let g = shell.global::<IslandData>();
        g.set_ai_busy(false);
        match result {
            Ok(new_tasks) => {
                {
                    let mut t = self.tasks.lock().unwrap();
                    for task in new_tasks {
                        t.push((task.text, false, task.day));
                    }
                    save_tasks(&t);
                }
                self.push_tasks();
            }
            Err(e) => g.set_ai_error(e.into()),
        }
    }

    /// Sends one minimal chat completion so you can tell, from inside Settings, whether a
    /// 403/401 is your key vs. something in the app — without going back and forth in chat.
    fn test_nvidia(&self) {
        let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) else { return };
        let g = shell.global::<IslandData>();
        g.set_nvidia_test_busy(true);
        g.set_nvidia_test_result("".into());

        let (api_key, model) = {
            let c = self.config.lock().unwrap();
            (c.nvidia_api_key.clone(), c.nvidia_model.clone())
        };
        let lumen = self.clone();
        std::thread::spawn(move || {
            let result = lumen_core::ai_chat(&api_key, &model, &[], "Reply with just \"pong\".", None);
            let _ = slint::invoke_from_event_loop(move || {
                let Some(shell) = lumen.shell.as_ref().and_then(|s| s.upgrade()) else { return };
                let g = shell.global::<IslandData>();
                g.set_nvidia_test_busy(false);
                match result {
                    Ok(reply) => {
                        g.set_nvidia_test_ok(true);
                        g.set_nvidia_test_result(format!("Connected — model replied: \"{}\"", reply.trim()).into());
                    }
                    Err(e) => {
                        g.set_nvidia_test_ok(false);
                        g.set_nvidia_test_result(e.into());
                    }
                }
            });
        });
    }

    fn chat_state(&self) -> String {
        self.shell
            .as_ref()
            .and_then(|s| s.upgrade())
            .map(|shell| shell.global::<IslandData>().get_chat_state().to_string())
            .unwrap_or_else(|| "idle".to_string())
    }

    /// `payload` is `"1|<text>"` (attach a screenshot) or `"0|<text>"` — nothing about the
    /// screen is captured unless the user turned that toggle on for this message. Screen
    /// capture and the network call both happen on a thread spawned here, never before.
    fn chat_send(&self, payload: &str) {
        if self.chat_state() != "idle" {
            return;
        }
        let (attach, text) = payload.split_once('|').unwrap_or(("0", payload));
        self.run_chat_turn(text, attach == "1", false);
    }

    /// Click on the assistant orb (idle pill or in-panel mic): listens once, then feeds the
    /// transcript through the same chat turn and speaks the reply back. Nothing about the
    /// microphone is touched until this fires, and nothing keeps listening afterwards.
    fn chat_voice_start(&self) {
        if self.chat_state() != "idle" {
            return;
        }
        let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) else { return };
        let g = shell.global::<IslandData>();
        if self.config.lock().unwrap().nvidia_api_key.trim().is_empty() {
            g.set_chat_error("Add your NVIDIA API key in Settings first.".into());
            g.set_chat_error_is_mic(false);
            return;
        }
        g.set_chat_state("listening".into());
        g.set_chat_error("".into());

        let lumen = self.clone();
        std::thread::spawn(move || {
            let result = lumen_core::voice_listen();
            let _ = slint::invoke_from_event_loop(move || match result {
                Ok(text) => lumen.run_chat_turn(&text, false, true),
                Err(e) => lumen.set_chat_idle_with_error(e, true),
            });
        });
    }

    fn set_chat_idle_with_error(&self, err: String, is_mic: bool) {
        let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) else { return };
        let g = shell.global::<IslandData>();
        g.set_chat_state("idle".into());
        g.set_chat_error(err.into());
        g.set_chat_error_is_mic(is_mic);
    }

    fn run_chat_turn(&self, text: &str, attach: bool, speak_reply: bool) {
        let text = text.to_string();
        if text.trim().is_empty() {
            return;
        }

        let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) else { return };
        let g = shell.global::<IslandData>();
        g.set_chat_state("thinking".into());
        g.set_chat_error("".into());

        self.chat_display.lock().unwrap().push((true, text.clone(), attach));
        self.push_chat();

        let (api_key, model) = {
            let c = self.config.lock().unwrap();
            (c.nvidia_api_key.clone(), c.nvidia_model.clone())
        };
        let history = self.chat_history.lock().unwrap().clone();
        let lumen = self.clone();

        std::thread::spawn(move || {
            let shot = if attach { lumen_core::capture_screenshot_png(1280).ok() } else { None };
            let result = lumen_core::ai_chat(&api_key, &model, &history, &text, shot.as_deref());
            let _ = slint::invoke_from_event_loop(move || {
                lumen.on_chat_result(text, result, speak_reply);
            });
        });
    }

    fn on_chat_result(&self, user_text: String, result: Result<String, String>, speak_reply: bool) {
        match result {
            Ok(reply) => {
                {
                    let mut h = self.chat_history.lock().unwrap();
                    h.push(lumen_core::ChatTurn { role: "user", text: user_text });
                    h.push(lumen_core::ChatTurn { role: "assistant", text: reply.clone() });
                    if h.len() > 24 {
                        let excess = h.len() - 24;
                        h.drain(0..excess);
                    }
                }
                self.chat_display.lock().unwrap().push((false, reply.clone(), false));
                self.push_chat();

                if speak_reply {
                    let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) else { return };
                    shell.global::<IslandData>().set_chat_state("speaking".into());
                    let lumen = self.clone();
                    std::thread::spawn(move || {
                        let spoken = lumen_core::voice_speak(&reply);
                        let _ = slint::invoke_from_event_loop(move || {
                            let Some(shell) = lumen.shell.as_ref().and_then(|s| s.upgrade()) else { return };
                            let g = shell.global::<IslandData>();
                            g.set_chat_state("idle".into());
                            if let Err(e) = spoken {
                                g.set_chat_error(e.into());
                            }
                        });
                    });
                } else if let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) {
                    shell.global::<IslandData>().set_chat_state("idle".into());
                }
            }
            Err(e) => self.set_chat_idle_with_error(e, false),
        }
    }

    fn push_chat(&self) {
        let Some(shell) = self.shell.as_ref().and_then(|s| s.upgrade()) else { return };
        let items: Vec<SlintChatMessage> = self
            .chat_display
            .lock()
            .unwrap()
            .iter()
            .map(|(from_user, text, has_image)| SlintChatMessage {
                from_user: *from_user,
                text: text.as_str().into(),
                has_image: *has_image,
            })
            .collect();
        shell.global::<IslandData>().set_chat_messages(slint::ModelRc::new(slint::VecModel::from(items)));
    }

    // ---- Internal state setters ----

    fn set_content(&self, content: ContentState) {
        let mut state = self.state.lock().unwrap();
        state.content = content;
    }

    fn set_mic(&self, active: bool) {
        let mut state = self.state.lock().unwrap();
        state.mic = active;
    }

    fn set_camera(&self, active: bool) {
        let mut state = self.state.lock().unwrap();
        state.camera = active;
    }

    fn set_expanded(&self, expanded: bool) {
        let mut state = self.state.lock().unwrap();
        state.expanded = expanded;
    }
}

fn format_clock_time() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    unsafe {
        let st = GetLocalTime();
        let hour = st.wHour;
        let minute = st.wMinute;
        let is_pm = hour >= 12;
        let h12 = match hour % 12 {
            0 => 12,
            h => h,
        };
        format!("{:02}:{:02} {}", h12, minute, if is_pm { "PM" } else { "AM" })
    }
}

fn set_clock_parts(shell: &Shell) {
    let full = format_clock_time();
    let (hm, ap) = full.split_once(' ').unwrap_or((full.as_str(), ""));
    let g = shell.global::<IslandData>();
    g.set_clock_hm(hm.into());
    g.set_clock_ampm(ap.into());
}

/// "Monday · April 14" — full weekday and month, for the big clock card.
fn format_date() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    const MONTHS: [&str; 12] =
        ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    unsafe {
        let st = GetLocalTime();
        format!("{} · {} {}", DAYS[st.wDayOfWeek as usize % 7], MONTHS[(st.wMonth as usize + 11) % 12], st.wDay)
    }
}

fn set_run_at_startup(enable: bool) {
    use std::os::windows::process::CommandExt;
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let mut cmd = std::process::Command::new("reg");
    if enable {
        let Ok(exe) = std::env::current_exe() else { return };
        cmd.args(["add", KEY, "/v", "LumenPlus", "/t", "REG_SZ", "/d"]).arg(exe).arg("/f");
    } else {
        cmd.args(["delete", KEY, "/v", "LumenPlus", "/f"]);
    }
    let _ = cmd.creation_flags(0x0800_0000).status();
}

fn ago(t: SystemTime) -> String {
    let secs = SystemTime::now().duration_since(t).map(|d| d.as_secs()).unwrap_or(0);
    match secs {
        0..=59 => "now".into(),
        60..=3599 => format!("{}m ago", secs / 60),
        3600..=86399 => format!("{}h ago", secs / 3600),
        _ => format!("{}d ago", secs / 86400),
    }
}

/// Sort key for the lightweight text-timeline: Today, Tomorrow, other named days (in the
/// order the AI or the user gave them), then unscheduled tasks last.
fn day_rank(day: &str) -> (u8, usize) {
    match day.to_ascii_lowercase().as_str() {
        "today" => (0, 0),
        "tomorrow" => (1, 0),
        "" => (3, 0),
        _ => (2, day.len()),
    }
}

fn tasks_path() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into())).join("LumenPlus").join("tasks.txt")
}

/// Format: `done|day|text` (one per line). Falls back to the older `done|text` (no day
/// field) so tasks saved before the AI organizer was added still load correctly.
fn load_tasks() -> Vec<(String, bool, String)> {
    std::fs::read_to_string(tasks_path())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut parts = l.splitn(3, '|');
            let done = parts.next()? == "1";
            let rest = parts.next()?;
            match parts.next() {
                Some(text) => Some((text.to_string(), done, rest.to_string())),
                None => Some((rest.to_string(), done, String::new())),
            }
        })
        .collect()
}

fn save_tasks(tasks: &[(String, bool, String)]) {
    let path = tasks_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let text: String = tasks
        .iter()
        .map(|(t, d, day)| {
            format!(
                "{}|{}|{}\n",
                if *d { 1 } else { 0 },
                day.replace(['\n', '|'], " "),
                t.replace('\n', " ")
            )
        })
        .collect();
    let _ = std::fs::write(path, text);
}

fn run_quick(kind: &str) {
    use std::os::windows::process::CommandExt;
    use windows::Win32::UI::Input::KeyboardAndMouse::{KEYEVENTF_KEYUP, VIRTUAL_KEY, keybd_event};
    let key = |vk: u16, up: bool| unsafe {
        keybd_event(vk as u8, 0, if up { KEYEVENTF_KEYUP } else { Default::default() }, 0);
    };
    let _ = VIRTUAL_KEY(0);
    let spawn = |exe: &str, args: &[&str]| {
        let _ = std::process::Command::new(exe).args(args).creation_flags(0x0800_0000).spawn();
    };
    match kind {
        "lock" => spawn("rundll32.exe", &["user32.dll,LockWorkStation"]),
        "sleep" => spawn("rundll32.exe", &["powrprof.dll,SetSuspendState", "0,1,0"]),
        "taskmgr" => spawn("taskmgr.exe", &[]),
        "mute" => {
            key(0xAD, false);
            key(0xAD, true);
        }
        "snip" => {
            for vk in [0x5B, 0x10, 0x53] { key(vk, false); }
            for vk in [0x53, 0x10, 0x5B] { key(vk, true); }
        }
        _ => {}
    }
}

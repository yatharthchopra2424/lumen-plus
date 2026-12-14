use std::sync::Arc;

use anyhow::Result;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
};

use crate::{
    bus::{EventReceiver, EventSender, create_bus},
    runtime::RuntimeState,
    services::{
        Service,
        audio::AudioSpectrumService,
        battery::BatteryService,
        bluetooth::BluetoothService,
        brightness::BrightnessService,
        camera::CameraService,
        clipboard::ClipboardService,
        developer::DeveloperService,
        fullscreen::FullscreenService,
        hotkey::HotkeyService,
        media::MediaService,
        microphone::MicrophoneService,
        network::NetworkService,
        notifications::NotificationService,
        system_stats::SystemService,
        volume::VolumeService,
        wifi::WifiService,
    },
    utils::{artwork_dir, cache_dir, icons_dir},
};

pub struct IslandCore {
    tx: EventSender,
    rx: EventReceiver,
    runtime: Arc<RuntimeState>,
    executor: tokio::runtime::Runtime,
}

impl IslandCore {
    pub fn new() -> Self {
        let (tx, rx) = create_bus();

        let _ = std::fs::create_dir_all(cache_dir());
        let _ = std::fs::create_dir_all(artwork_dir());
        let _ = std::fs::create_dir_all(icons_dir());

        Self {
            tx,
            rx,
            runtime: Arc::new(RuntimeState::new()),
            executor: tokio::runtime::Runtime::new().unwrap(),
        }
    }

    pub fn subscribe(&self) -> EventReceiver {
        self.rx.clone()
    }

    pub fn runtime(&self) -> Arc<RuntimeState> {
        self.runtime.clone()
    }

    pub fn sender(&self) -> EventSender {
        self.tx.clone()
    }

    pub fn start(&self) {
        let runtime = self.runtime.clone();
        let tx = self.tx.clone();
        let handle = &self.executor.handle();

        // Tier 1 always-on (existing)
        run_service::<MediaService>(handle, tx.clone(), runtime.clone());
        run_service::<NotificationService>(handle, tx.clone(), runtime.clone());
        run_service::<CameraService>(handle, tx.clone(), runtime.clone());
        run_service::<MicrophoneService>(handle, tx.clone(), runtime.clone());
        run_service::<AudioSpectrumService>(handle, tx.clone(), runtime.clone());

        // Tier 1 new
        run_service::<VolumeService>(handle, tx.clone(), runtime.clone());
        run_service::<BatteryService>(handle, tx.clone(), runtime.clone());
        run_service::<WifiService>(handle, tx.clone(), runtime.clone());
        run_service::<BluetoothService>(handle, tx.clone(), runtime.clone());
        run_service::<BrightnessService>(handle, tx.clone(), runtime.clone());
        run_service::<HotkeyService>(handle, tx.clone(), runtime.clone());
        run_service::<FullscreenService>(handle, tx.clone(), runtime.clone());

        // Tier 2 lazy
        run_service::<ClipboardService>(handle, tx.clone(), runtime.clone());
        run_service::<SystemService>(handle, tx.clone(), runtime.clone());
        run_service::<NetworkService>(handle, tx.clone(), runtime.clone());

        // Tier 3 dev (starts but idles unless configured)
        run_service::<DeveloperService>(handle, tx.clone(), runtime.clone());
    }

    pub fn dismiss_notification(&self, id: u64) {
        self.runtime.notifications.lock().unwrap().retain(|n| n.id != id);
        let _ = self.tx.send(crate::CoreEvent::Arbitrary);
    }

    async fn current_session(&self) -> Result<GlobalSystemMediaTransportControlsSession> {
        let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.await?;
        Ok(manager.GetCurrentSession()?)
    }

    pub async fn toggle_playback(&self) -> Result<()> {
        let session = self.current_session().await?;
        session.TryTogglePlayPauseAsync()?.await?;
        Ok(())
    }

    pub async fn next(&self) -> Result<()> {
        let session = self.current_session().await?;
        session.TrySkipNextAsync()?.await?;
        Ok(())
    }

    pub async fn previous(&self) -> Result<()> {
        let session = self.current_session().await?;
        session.TrySkipPreviousAsync()?.await?;
        Ok(())
    }

    pub async fn seek(&self, position_ms: u64) -> Result<()> {
        let session = self.current_session().await?;
        session.TryChangePlaybackPositionAsync((position_ms * 10_000) as i64)?.await?;
        Ok(())
    }
}

fn run_service<S: Service>(
    handle: &tokio::runtime::Handle,
    tx: EventSender,
    runtime: Arc<RuntimeState>,
) {
    handle.spawn(async move {
        S::new().run(tx, runtime).await;
    });
}

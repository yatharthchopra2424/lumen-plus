//! Wi-Fi / network status. Event-driven: WinRT `NetworkStatusChanged` fires whenever the
//! connection profile, connectivity level or signal changes — no polling thread.

use std::sync::Arc;

use async_trait::async_trait;
use windows::Networking::Connectivity::{
    NetworkConnectivityLevel, NetworkInformation, NetworkStatusChangedEventHandler,
};

use crate::{CoreEvent, WifiState, bus::EventSender, runtime::RuntimeState, services::Service};

pub struct WifiService;

#[async_trait]
impl Service for WifiService {
    fn new() -> Self {
        Self
    }

    async fn run(self, tx: EventSender, runtime: Arc<RuntimeState>) {
        publish(&tx, &runtime);

        let (tx2, rt2) = (tx.clone(), runtime.clone());
        let handler = NetworkStatusChangedEventHandler::new(move |_| {
            publish(&tx2, &rt2);
            Ok(())
        });
        // The registration must outlive this task; it lives for the whole process.
        let _ = NetworkInformation::NetworkStatusChanged(&handler);
        std::mem::forget(handler);
    }
}

fn publish(tx: &EventSender, runtime: &Arc<RuntimeState>) {
    let state = probe();
    let changed = runtime.wifi.read().unwrap().as_ref().map(|w| w != &state).unwrap_or(true);
    if changed {
        *runtime.wifi.write().unwrap() = Some(state.clone());
        let _ = tx.send(CoreEvent::WifiChanged(state));
    }
}

fn probe() -> WifiState {
    let offline = WifiState { connected: false, ssid: None, signal: 0 };
    let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() else {
        return offline;
    };
    let level = profile.GetNetworkConnectivityLevel().unwrap_or(NetworkConnectivityLevel::None);
    if level.0 < NetworkConnectivityLevel::InternetAccess.0 {
        return offline;
    }
    let is_wifi = profile.IsWlanConnectionProfile().unwrap_or(false);
    let ssid = if is_wifi { profile.ProfileName().ok().map(|h| h.to_string()) } else { None };
    let bars = profile
        .GetSignalBars()
        .ok()
        .and_then(|r| r.Value().ok())
        .map(|b| b as u32 * 20)
        .unwrap_or(if is_wifi { 60 } else { 100 });
    WifiState { connected: true, ssid, signal: bars.min(100) as u8 }
}

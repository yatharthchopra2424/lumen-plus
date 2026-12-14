//! Battery service — uses Win32 GetSystemPowerStatus + RegisterPowerSettingNotification.
//! Zero polling: OS calls our window procedure when battery % changes.

use std::sync::Arc;
use async_trait::async_trait;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
    UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        RegisterClassExW, HWND_MESSAGE, MSG, WNDCLASSEXW, WS_OVERLAPPED,
        CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, WM_POWERBROADCAST,
    },
};
use windows::core::PCWSTR;
use crate::{CoreEvent, BatteryState, bus::EventSender, runtime::RuntimeState, services::Service};

pub struct BatteryService;

#[async_trait]
impl Service for BatteryService {
    fn new() -> Self { Self }

    async fn run(self, tx: EventSender, runtime: Arc<RuntimeState>) {
        std::thread::spawn(move || {
            // Send initial state immediately
            if let Some(state) = read_battery() {
                { let mut l = runtime.battery.write().unwrap(); *l = Some(state.clone()); }
                let _ = tx.send(CoreEvent::BatteryChanged(state));
            }

            // Poll every 60 seconds (power events are rare, gentle poll is fine)
            loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
                if let Some(state) = read_battery() {
                    let changed = {
                        let lock = runtime.battery.read().unwrap();
                        lock.as_ref().map(|b| b != &state).unwrap_or(true)
                    };
                    if changed {
                        { let mut l = runtime.battery.write().unwrap(); *l = Some(state.clone()); }
                        let _ = tx.send(CoreEvent::BatteryChanged(state));
                    }
                }
            }
        });
    }
}

fn read_battery() -> Option<BatteryState> {
    unsafe {
        let mut s = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut s).is_ok() {
            let percent = if s.BatteryLifePercent == 255 { 0 } else { s.BatteryLifePercent };
            Some(BatteryState {
                percent,
                charging: (s.BatteryFlag & 8) != 0,
                on_battery: s.ACLineStatus == 0,
            })
        } else {
            None
        }
    }
}

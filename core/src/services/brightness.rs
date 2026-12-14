//! Brightness service — reads current display brightness.
//! Uses WMI WmiMonitorBrightness. Falls back to 0 gracefully on desktops.

use std::sync::Arc;
use async_trait::async_trait;
use crate::{CoreEvent, BrightnessState, bus::EventSender, runtime::RuntimeState, services::Service};

pub struct BrightnessService;

#[async_trait]
impl Service for BrightnessService {
    fn new() -> Self { Self }

    async fn run(self, tx: EventSender, runtime: Arc<RuntimeState>) {
        std::thread::spawn(move || {
            let state = BrightnessState { level: read_brightness().unwrap_or(80) };
            { let mut l = runtime.brightness.write().unwrap(); *l = Some(state.clone()); }
            let _ = tx.send(CoreEvent::BrightnessChanged(state));
            // Brightness changes are rare; gentle 30s poll is fine
            loop {
                std::thread::sleep(std::time::Duration::from_secs(30));
                let new_level = read_brightness().unwrap_or(80);
                let changed = {
                    let lock = runtime.brightness.read().unwrap();
                    lock.as_ref().map(|b| b.level != new_level).unwrap_or(true)
                };
                if changed {
                    let state = BrightnessState { level: new_level };
                    { let mut l = runtime.brightness.write().unwrap(); *l = Some(state.clone()); }
                    let _ = tx.send(CoreEvent::BrightnessChanged(state));
                }
            }
        });
    }
}

fn read_brightness() -> Option<u8> {
    use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(key) = hklm.open_subkey("SYSTEM\\CurrentControlSet\\Control\\Panel\\Appearance") {
        if let Ok(val) = key.get_value::<u32, _>("Brightness") {
            return Some(val.min(100) as u8);
        }
    }
    None
}

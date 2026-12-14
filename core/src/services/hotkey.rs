//! Global hotkey service - registers Win+Shift+I to toggle the island.

use std::sync::Arc;
use async_trait::async_trait;
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{RegisterHotKey, MOD_WIN, MOD_SHIFT, VK_I},
    WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY},
};
use crate::{CoreEvent, bus::EventSender, runtime::RuntimeState, services::Service};

const HOTKEY_ID: i32 = 1;

pub struct HotkeyService;

#[async_trait]
impl Service for HotkeyService {
    fn new() -> Self { Self }

    async fn run(self, tx: EventSender, _runtime: Arc<RuntimeState>) {
        std::thread::spawn(move || {
            unsafe {
                let _ = RegisterHotKey(
                    None,
                    HOTKEY_ID,
                    MOD_WIN | MOD_SHIFT,
                    VK_I.0 as u32,
                );

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    if msg.message == WM_HOTKEY && msg.wParam.0 as i32 == HOTKEY_ID {
                        let _ = tx.send(CoreEvent::HotkeyPressed);
                    }
                }
            }
        });
    }
}

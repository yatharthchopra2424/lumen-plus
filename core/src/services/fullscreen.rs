use std::sync::Arc;
use std::sync::atomic::Ordering;
use async_trait::async_trait;
use crate::{CoreEvent, bus::EventSender, runtime::RuntimeState, services::Service};

pub struct FullscreenService;

#[async_trait]
impl Service for FullscreenService {
    fn new() -> Self { Self }

    async fn run(self, tx: EventSender, runtime: Arc<RuntimeState>) {
        std::thread::spawn(move || {
            let mut was = false;
            loop {
                let is = is_fullscreen();
                if is != was {
                    was = is;
                    runtime.fullscreen.store(is, Ordering::Relaxed);
                    let _ = tx.send(CoreEvent::FullscreenChanged(is));
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        });
    }
}

fn is_fullscreen() -> bool {
    use windows::Win32::{
        Foundation::RECT,
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect},
        Graphics::Gdi::{MonitorFromWindow, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO},
    };
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() { return false; }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(monitor, &mut mi).as_bool() { return false; }
        let mut wr = RECT::default();
        if GetWindowRect(hwnd, &mut wr).is_err() { return false; }
        wr.left <= mi.rcMonitor.left && wr.top <= mi.rcMonitor.top
            && wr.right >= mi.rcMonitor.right && wr.bottom >= mi.rcMonitor.bottom
    }
}

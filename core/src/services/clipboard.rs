use std::{sync::Arc, time::SystemTime};
use async_trait::async_trait;
use crate::{CoreEvent, ClipboardEntry, ClipboardKind, bus::EventSender, runtime::RuntimeState, services::Service};

pub struct ClipboardService;

#[async_trait]
impl Service for ClipboardService {
    fn new() -> Self { Self }

    async fn run(self, tx: EventSender, runtime: Arc<RuntimeState>) {
        std::thread::spawn(move || {
            let mut last_seq = get_seq();
            loop {
                std::thread::sleep(std::time::Duration::from_millis(300));
                let seq = get_seq();
                if seq != last_seq {
                    last_seq = seq;
                    if let Some(text) = read_text() {
                        if !text.is_empty() {
                            let entry = ClipboardEntry {
                                kind: ClipboardKind::Text,
                                text: Some(text),
                                image_thumb: None,
                                file_path: None,
                                created_at: SystemTime::now(),
                            };
                            runtime.push_clipboard(entry.clone());
                            let _ = tx.send(CoreEvent::ClipboardChanged(entry));
                        }
                    }
                }
            }
        });
    }
}

fn get_seq() -> u32 {
    use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
    unsafe { GetClipboardSequenceNumber() }
}

fn read_text() -> Option<String> {
    use windows::Win32::System::DataExchange::{
        OpenClipboard, CloseClipboard, GetClipboardData, IsClipboardFormatAvailable,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    use windows::Win32::Foundation::HGLOBAL;

    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT).is_err() { return None; }
        if OpenClipboard(None).is_err() { return None; }

        let result = (|| -> Option<String> {
            let h = GetClipboardData(CF_UNICODETEXT).ok()?;
            let ptr = GlobalLock(HGLOBAL(h.0));
            if ptr.is_null() { return None; }
            let s = ptr as *const u16;
            let mut len = 0usize;
            while *s.add(len) != 0 { len += 1; }
            let slice = std::slice::from_raw_parts(s, len);
            let result = String::from_utf16(slice).ok();
            let _ = GlobalUnlock(HGLOBAL(h.0));
            result
        })();

        let _ = CloseClipboard();
        result
    }
}

/// Put UTF-16 text on the system clipboard (used when a history entry is clicked).
pub fn set_clipboard_text(text: &str) -> bool {
    use windows::Win32::{
        Foundation::{HANDLE, HGLOBAL},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        },
    };
    const CF_UNICODETEXT: u32 = 13;
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let ok = (|| -> Option<()> {
            let h: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2).ok()?;
            let p = GlobalLock(h) as *mut u16;
            if p.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
            let _ = GlobalUnlock(h);
            SetClipboardData(CF_UNICODETEXT, Some(HANDLE(h.0))).ok()?;
            Some(())
        })()
        .is_some();
        let _ = CloseClipboard();
        ok
    }
}

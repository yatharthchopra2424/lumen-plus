//! System stats service — real CPU (GetSystemTimes delta) + RAM (GlobalMemoryStatusEx).
//! Sampling is the one unavoidable timer in the app: it is skipped entirely while a
//! fullscreen app hides the island.

use std::{
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use async_trait::async_trait;
use windows::Win32::{
    Foundation::FILETIME,
    System::{
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
    },
};

use crate::{CoreEvent, SystemSnapshot, bus::EventSender, runtime::RuntimeState, services::Service};

pub struct SystemService;

#[async_trait]
impl Service for SystemService {
    fn new() -> Self {
        Self
    }

    async fn run(self, tx: EventSender, runtime: Arc<RuntimeState>) {
        std::thread::spawn(move || {
            let mut prev = read_times();
            loop {
                std::thread::sleep(Duration::from_secs(2));
                if runtime.fullscreen.load(Ordering::Relaxed) {
                    prev = read_times();
                    continue;
                }
                let now = read_times();
                let cpu = match (prev, now) {
                    (Some(p), Some(n)) => {
                        let idle = n.0.saturating_sub(p.0) as f64;
                        let total = (n.1.saturating_sub(p.1) + n.2.saturating_sub(p.2)) as f64;
                        if total > 0.0 { (100.0 * (1.0 - idle / total)).clamp(0.0, 100.0) as f32 } else { 0.0 }
                    }
                    _ => 0.0,
                };
                prev = now;
                if let Some(snap) = read_memory(cpu) {
                    *runtime.system.write().unwrap() = Some(snap.clone());
                    let _ = tx.send(CoreEvent::SystemUpdated(snap));
                }
            }
        });
    }
}

fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

/// (idle, kernel, user) — kernel already includes idle time.
fn read_times() -> Option<(u64, u64, u64)> {
    let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)).ok()? };
    Some((ft(i), ft(k), ft(u)))
}

fn read_memory(cpu_percent: f32) -> Option<SystemSnapshot> {
    unsafe {
        let mut mem = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        GlobalMemoryStatusEx(&mut mem).ok()?;
        Some(SystemSnapshot {
            cpu_percent,
            ram_used: mem.ullTotalPhys - mem.ullAvailPhys,
            ram_total: mem.ullTotalPhys,
        })
    }
}

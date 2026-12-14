//! Network throughput — samples GetIfTable2 octet counters and reports byte/s deltas.

use std::{
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};

use async_trait::async_trait;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};

use crate::{CoreEvent, NetworkSnapshot, bus::EventSender, runtime::RuntimeState, services::Service};

pub struct NetworkService;

#[async_trait]
impl Service for NetworkService {
    fn new() -> Self {
        Self
    }

    async fn run(self, tx: EventSender, runtime: Arc<RuntimeState>) {
        std::thread::spawn(move || {
            let mut prev = read_octets().map(|o| (o, Instant::now()));
            loop {
                std::thread::sleep(Duration::from_secs(2));
                if runtime.fullscreen.load(Ordering::Relaxed) {
                    prev = read_octets().map(|o| (o, Instant::now()));
                    continue;
                }
                let now = read_octets().map(|o| (o, Instant::now()));
                if let (Some(((prx, ptx), pt)), Some(((rx, txb), t))) = (prev, now) {
                    let secs = t.duration_since(pt).as_secs_f64().max(0.001);
                    let snap = NetworkSnapshot {
                        rx_bps: (rx.saturating_sub(prx) as f64 / secs) as u64,
                        tx_bps: (txb.saturating_sub(ptx) as f64 / secs) as u64,
                    };
                    *runtime.network.write().unwrap() = Some(snap.clone());
                    let _ = tx.send(CoreEvent::NetworkUpdated(snap));
                }
                prev = now;
            }
        });
    }
}

/// Total (in, out) octets across all non-loopback interfaces.
fn read_octets() -> Option<(u64, u64)> {
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return None;
        }
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let (mut rx, mut tx) = (0u64, 0u64);
        for r in rows {
            // Type 24 = software loopback; OperStatus 1 = up
            if r.Type != 24 && r.OperStatus.0 == 1 {
                rx += r.InOctets;
                tx += r.OutOctets;
            }
        }
        FreeMibTable(table as *const _);
        Some((rx, tx))
    }
}

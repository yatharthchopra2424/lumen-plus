//! Bluetooth service — reports BT adapter state.

use std::sync::Arc;
use async_trait::async_trait;
use crate::{CoreEvent, BluetoothState, bus::EventSender, runtime::RuntimeState, services::Service};

pub struct BluetoothService;

#[async_trait]
impl Service for BluetoothService {
    fn new() -> Self { Self }

    async fn run(self, tx: EventSender, runtime: Arc<RuntimeState>) {
        std::thread::spawn(move || {
            // Send initial state
            let state = BluetoothState { enabled: false, device_count: 0 };
            { let mut l = runtime.bluetooth.write().unwrap(); *l = Some(state.clone()); }
            let _ = tx.send(CoreEvent::BluetoothChanged(state));

            // Future: integrate WinRT Devices.Radios for real BT status
            // For now, runs once and stays idle (BT changes are rare)
        });
    }
}

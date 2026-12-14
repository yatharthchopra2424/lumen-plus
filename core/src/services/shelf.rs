//! File shelf service — stores PathBuf entries from drag-and-drop.
//! The actual drag/drop event is caught in the Slint window; this module
//! provides the store and thumbnail generation.

use std::{path::PathBuf, sync::Arc};
use async_trait::async_trait;
use crate::{CoreEvent, bus::EventSender, runtime::RuntimeState, services::Service};

pub struct FileShelfService;

#[async_trait]
impl Service for FileShelfService {
    fn new() -> Self { Self }

    async fn run(self, _tx: EventSender, _runtime: Arc<RuntimeState>) {
        // File shelf is driven by UI drag/drop events, not a background thread.
        // The UI crate calls core.sender().send(CoreEvent::FileDropped(path)).
    }
}

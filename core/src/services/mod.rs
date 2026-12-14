use std::sync::Arc;

use async_trait::async_trait;

use crate::{bus::EventSender, runtime::RuntimeState};

pub mod audio;
pub mod battery;
pub mod bluetooth;
pub mod brightness;
pub mod camera;
pub mod clipboard;
pub mod developer;
pub mod fullscreen;
pub mod hotkey;
pub mod media;
pub mod microphone;
pub mod network;
pub mod notifications;
pub mod shelf;
pub mod system_stats;
pub mod volume;
pub mod wifi;

#[async_trait]
pub trait Service: Send + Sync {
    fn new() -> Self
    where
        Self: Sized;

    async fn run(self, tx: EventSender, runtime: Arc<RuntimeState>);
}

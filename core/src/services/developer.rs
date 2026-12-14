//! Developer module — GitHub notifications, build status, Pomodoro.
//! All opt-in: disabled unless show_developer = true in config.

use std::sync::Arc;
use async_trait::async_trait;
use crate::{CoreEvent, GithubEvent, bus::EventSender, runtime::RuntimeState, services::Service};

pub struct DeveloperService;

#[async_trait]
impl Service for DeveloperService {
    fn new() -> Self { Self }

    async fn run(self, _tx: EventSender, _runtime: Arc<RuntimeState>) {
        // Developer modules are controlled by config.show_developer.
        // Implementation: GitHub polling, build pipe listener, pomodoro timer.
        // Stubs in place - full implementation in Phase 3 milestones.
    }
}

use lumen_core::{MediaState, NotificationState, VolumeState, BatteryState, BrightnessState};

use crate::geometry::IslandBounds;

#[derive(Debug, Clone)]
pub struct IslandState {
    pub content: ContentState,

    pub mic: bool,
    pub camera: bool,

    pub expanded: bool,
}

impl IslandState {
    pub fn new() -> Self {
        Self { content: ContentState::Idle, mic: false, camera: false, expanded: false }
    }

    pub fn bounds(&self) -> IslandBounds {
        match (&self.content, self.expanded) {
            // Idle: always-visible slim notch
            (ContentState::Idle, false) => IslandBounds { y: 8, width: 280, height: 32, radius: 16 },
            (ContentState::Idle, true)  => IslandBounds { y: 8, width: 480, height: 380, radius: 28 },

            // Media
            (ContentState::Media(_), false) => IslandBounds { y: 8, width: 260, height: 48, radius: 24 },
            (ContentState::Media(_), true)  => IslandBounds { y: 8, width: 480, height: 380, radius: 28 },

            // Notification
            (ContentState::Notification(_), false) => IslandBounds { y: 8, width: 320, height: 80, radius: 24 },
            (ContentState::Notification(_), true)  => IslandBounds { y: 8, width: 480, height: 380, radius: 28 },

            // Volume HUD
            (ContentState::VolumeHud(_), false) => IslandBounds { y: 8, width: 280, height: 48, radius: 24 },
            (ContentState::VolumeHud(_), true)  => IslandBounds { y: 8, width: 480, height: 380, radius: 28 },

            // Brightness HUD
            (ContentState::BrightnessHud(_), false) => IslandBounds { y: 8, width: 280, height: 48, radius: 24 },
            (ContentState::BrightnessHud(_), true)  => IslandBounds { y: 8, width: 480, height: 380, radius: 28 },

            // Battery
            (ContentState::Battery(_), false) => IslandBounds { y: 8, width: 240, height: 48, radius: 24 },
            (ContentState::Battery(_), true)  => IslandBounds { y: 8, width: 480, height: 380, radius: 28 },

            // Clipboard
            (ContentState::Clipboard, false) => IslandBounds { y: 8, width: 280, height: 48, radius: 24 },
            (ContentState::Clipboard, true)  => IslandBounds { y: 8, width: 480, height: 380, radius: 28 },

            // System stats
            (ContentState::System, false) => IslandBounds { y: 8, width: 300, height: 48, radius: 24 },
            (ContentState::System, true)  => IslandBounds { y: 8, width: 480, height: 380, radius: 28 },

            // Developer
            (ContentState::Developer, false) => IslandBounds { y: 8, width: 280, height: 48, radius: 24 },
            (ContentState::Developer, true)  => IslandBounds { y: 8, width: 480, height: 380, radius: 28 },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ContentState {
    Idle,
    Media(MediaState),
    Notification(NotificationState),
    VolumeHud(VolumeState),
    BrightnessHud(BrightnessState),
    Battery(BatteryState),
    Clipboard,
    System,
    Developer,
}

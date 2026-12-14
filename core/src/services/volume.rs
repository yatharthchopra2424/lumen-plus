//! Volume service — polls system volume on change using Windows Audio API.

use std::sync::Arc;
use async_trait::async_trait;
use crate::{CoreEvent, VolumeState, bus::EventSender, runtime::RuntimeState, services::Service};

pub struct VolumeService;

#[async_trait]
impl Service for VolumeService {
    fn new() -> Self { Self }

    async fn run(self, tx: EventSender, runtime: Arc<RuntimeState>) {
        std::thread::spawn(move || {
            let initial = read_volume().unwrap_or(VolumeState { level: 1.0, muted: false });
            { let mut l = runtime.volume.write().unwrap(); *l = Some(initial.clone()); }
            let _ = tx.send(CoreEvent::VolumeChanged(initial));

            loop {
                std::thread::sleep(std::time::Duration::from_millis(500));
                if let Some(state) = read_volume() {
                    let changed = {
                        let lock = runtime.volume.read().unwrap();
                        lock.as_ref().map(|v| (v.level - state.level).abs() > 0.01 || v.muted != state.muted).unwrap_or(true)
                    };
                    if changed {
                        { let mut l = runtime.volume.write().unwrap(); *l = Some(state.clone()); }
                        let _ = tx.send(CoreEvent::VolumeChanged(state));
                    }
                }
            }
        });
    }
}

fn read_volume() -> Option<VolumeState> {
    use windows::Win32::{
        System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED},
        Media::Audio::{
            eRender, eMultimedia, IMMDeviceEnumerator, MMDeviceEnumerator,
        },
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
        use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
        let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        let level = endpoint.GetMasterVolumeLevelScalar().ok()?;
        let muted = endpoint.GetMute().ok()?.as_bool();
        Some(VolumeState { level, muted })
    }
}

//! Voice I/O for the assistant orb.
//!
//! Text-to-speech uses classic SAPI (`ISpVoice::Speak`, blocks until the utterance
//! finishes). Speech-to-text uses the modern WinRT recognizer
//! (`SpeechRecognizer::RecognizeAsync`, blocked on with `.get()`). Both ship with Windows:
//! no API key, no network call, no extra process to run. Nothing here runs until `speak()`
//! or `listen_once()` is called, from a thread the caller spawns on demand — there is no
//! persistent recognizer, no open microphone stream, and no idle cost.

use windows::{
    Media::SpeechRecognition::SpeechRecognizer,
    Win32::{
        Media::Speech::{ISpVoice, SpVoice},
        System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
    },
    core::PCWSTR,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Speaks `text` aloud with the system's default SAPI voice; blocks until it finishes.
pub fn speak(text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Ok(());
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let voice: ISpVoice =
            CoCreateInstance(&SpVoice, None, CLSCTX_ALL).map_err(|e| format!("Couldn't start the system voice: {e}"))?;
        let buf = wide(text);
        // 0 = SPF_DEFAULT: synchronous, blocks until the utterance is done playing.
        voice.Speak(PCWSTR(buf.as_ptr()), 0, None).map_err(|e| format!("Couldn't speak: {e}"))?;
    }
    Ok(())
}

/// Listens once on the default microphone for a single utterance using Windows' own
/// dictation grammar, and returns the recognized text. Blocks for as long as the user is
/// speaking plus Windows' own trailing-silence timeout.
pub fn listen_once() -> Result<String, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let recognizer = SpeechRecognizer::new().map_err(|e| mic_err(&e))?;
    recognizer
        .CompileConstraintsAsync()
        .and_then(|op| op.join())
        .map_err(|e| mic_err(&e))?;
    let result = recognizer.RecognizeAsync().and_then(|op| op.join()).map_err(|e| mic_err(&e))?;
    let text = result.Text().map_err(|e| format!("Couldn't read what was heard: {e}"))?.to_string();
    if text.trim().is_empty() {
        // Surface exactly what Windows reported instead of a generic message — this is the
        // detail that actually explains *why* nothing came back (wrong mic, too quiet,
        // rejected as noise, timed out before you spoke, etc.).
        let status = result.Status().map(|s| format!("{s:?}")).unwrap_or_else(|_| "unknown".into());
        let confidence = result.Confidence().map(|c| format!("{c:?}")).unwrap_or_else(|_| "unknown".into());
        return Err(format!(
            "Didn't catch that (status: {status}, confidence: {confidence}). Check the right \
             microphone is selected as your default recording device, and speak right after \
             tapping the orb."
        ));
    }
    Ok(text)
}

fn mic_err(e: &windows::core::Error) -> String {
    format!(
        "Couldn't use the microphone ({e}). Check Settings > Privacy & security > Microphone \
         has microphone access and desktop-app access turned on."
    )
}

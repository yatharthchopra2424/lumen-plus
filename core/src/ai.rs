//! On-demand NVIDIA NIM call that turns pasted free text into a task list.
//!
//! This is deliberately NOT a `Service`: it owns no state, starts no thread, and runs no
//! timer. `organize()` is a plain blocking function that the caller runs on a thread it
//! spawns itself, only when the user pastes text and asks for it. Idle cost is zero — there
//! is nothing here to be idle.

use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct AiTask {
    pub text: String,
    pub day: String,
}

const ENDPOINT: &str = "https://integrate.api.nvidia.com/v1/chat/completions";
const SYSTEM_PROMPT: &str = "You are a task-planning assistant. The user pastes free-form notes, a brain dump, or a rough schedule. Extract concrete action items and reply with ONLY a JSON array, no markdown fences, no prose before or after. Each element must be an object: {\"text\": a short imperative task title, 80 characters or fewer, \"day\": one of \"Today\", \"Tomorrow\", a weekday name, a short date like \"Oct 3\", or \"\" if it has no clear timing}. Return at most 20 items, most important or urgent first.";

/// Blocking call — run this on its own thread. Returns a user-facing message on any failure
/// (no API key set, network error, or a reply that doesn't parse as the expected list).
pub fn organize(api_key: &str, model: &str, input: &str) -> Result<Vec<AiTask>, String> {
    if api_key.trim().is_empty() {
        return Err("Add your NVIDIA API key in Settings first.".into());
    }
    if input.trim().is_empty() {
        return Err("Paste some text first.".into());
    }

    let body = serde_json::json!({
        "model": model,
        "messages": [
            {"role": "system", "content": SYSTEM_PROMPT},
            {"role": "user", "content": input.chars().take(8000).collect::<String>()},
        ],
        "temperature": 0.2,
        "max_tokens": 1024,
        "stream": false,
    });

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(8))
        .timeout(std::time::Duration::from_secs(30))
        .build();

    let resp = agent
        .post(ENDPOINT)
        .set("Authorization", &format!("Bearer {api_key}"))
        .set("Content-Type", "application/json")
        .send_string(&body.to_string())
        .map_err(|e| describe_err(e))?;

    let text = resp.into_string().map_err(|e| format!("Couldn't read the response: {e}"))?;
    parse_response(&text)
}

fn describe_err(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_default();
            let snippet: String = body.chars().take(200).collect();
            format!("NVIDIA API returned {code}: {snippet}")
        }
        ureq::Error::Transport(t) => format!("Couldn't reach the NVIDIA API: {t}"),
    }
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}
#[derive(Deserialize)]
struct Choice {
    message: Message,
}
#[derive(Deserialize)]
struct Message {
    content: String,
}
#[derive(Deserialize)]
struct RawTask {
    text: String,
    #[serde(default)]
    day: String,
}

fn parse_response(body: &str) -> Result<Vec<AiTask>, String> {
    let parsed: ChatResponse =
        serde_json::from_str(body).map_err(|e| format!("Unexpected reply from the model: {e}"))?;
    let content = parsed.choices.first().map(|c| c.message.content.as_str()).unwrap_or("");
    let json_slice = extract_json_array(content).ok_or_else(|| "The model didn't return a task list.".to_string())?;
    let raw: Vec<RawTask> =
        serde_json::from_str(json_slice).map_err(|e| format!("Couldn't read the task list: {e}"))?;
    let tasks: Vec<AiTask> = raw
        .into_iter()
        .filter(|t| !t.text.trim().is_empty())
        .take(20)
        .map(|t| AiTask { text: t.text.trim().chars().take(120).collect(), day: t.day.trim().to_string() })
        .collect();
    if tasks.is_empty() {
        return Err("No action items found in that text.".into());
    }
    Ok(tasks)
}

/// The model sometimes wraps the array in a ```json fence or adds a leading sentence, so find
/// the first `[` .. matching last `]` rather than trusting the whole reply to be pure JSON.
fn extract_json_array(s: &str) -> Option<&str> {
    let start = s.find('[')?;
    let end = s.rfind(']')?;
    if end > start { Some(&s[start..=end]) } else { None }
}

// ---------------------------------------------------------------------------
// Chat assistant
// ---------------------------------------------------------------------------

/// An original system prompt for the island's personal-assistant chat. Not copied from any
/// other product's (leaked or otherwise) system prompt — written for this app specifically.
const CHAT_SYSTEM_PROMPT: &str = "You are the assistant built into Lumen+, a small always-on-top \
Windows desktop widget. You run in a narrow popup panel, so answers must be short: 2-4 sentences \
by default, longer only if the user's question genuinely needs a list or steps. No filler openers \
like \"Great question\" or \"Certainly!\" — start with the answer. Use plain text, not markdown \
headers; a short bullet list is fine when it's actually clearer than prose. When the user's \
message includes a screenshot of their screen, look at it and answer about what's actually shown \
rather than guessing. If you don't know something or the screenshot doesn't show it, say so \
plainly instead of inventing an answer. You cannot take actions on the user's computer yourself \
(no clicking, typing, or opening apps) — you can only see a screenshot when the user attaches one \
and talk them through what to do.";

#[derive(Debug, Clone)]
pub struct ChatTurn {
    pub role: &'static str,
    pub text: String,
}

/// One-off blocking chat call. `screenshot_png`, when given, is attached as an image on the
/// user's turn (OpenAI-compatible vision content array) — only sent because the caller
/// captured it in response to an explicit user action, never silently.
pub fn chat(
    api_key: &str,
    model: &str,
    history: &[ChatTurn],
    user_message: &str,
    screenshot_png: Option<&[u8]>,
) -> Result<String, String> {
    if api_key.trim().is_empty() {
        return Err("Add your NVIDIA API key in Settings first.".into());
    }
    if user_message.trim().is_empty() && screenshot_png.is_none() {
        return Err("Type a message first.".into());
    }

    let mut messages = vec![serde_json::json!({"role": "system", "content": CHAT_SYSTEM_PROMPT})];
    for turn in history.iter().rev().take(12).collect::<Vec<_>>().into_iter().rev() {
        messages.push(serde_json::json!({"role": turn.role, "content": turn.text}));
    }

    let user_content = match screenshot_png {
        Some(png) => {
            let b64 = base64_encode(png);
            serde_json::json!([
                {"type": "text", "text": user_message},
                {"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{b64}")}},
            ])
        }
        None => serde_json::json!(user_message),
    };
    messages.push(serde_json::json!({"role": "user", "content": user_content}));

    let body = serde_json::json!({
        "model": model,
        "messages": messages,
        "temperature": 0.4,
        "max_tokens": 700,
        "stream": false,
    });

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(8))
        .timeout(std::time::Duration::from_secs(45))
        .build();

    let resp = agent
        .post(ENDPOINT)
        .set("Authorization", &format!("Bearer {api_key}"))
        .set("Content-Type", "application/json")
        .send_string(&body.to_string())
        .map_err(describe_err)?;

    let text = resp.into_string().map_err(|e| format!("Couldn't read the response: {e}"))?;
    let parsed: ChatResponse = serde_json::from_str(&text).map_err(|e| format!("Unexpected reply from the model: {e}"))?;
    parsed
        .choices
        .first()
        .map(|c| c.message.content.clone())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "The model returned an empty reply.".to_string())
}

/// Minimal base64 (standard alphabet, padded) — avoids pulling in a whole crate for one call site.
fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(b2 & 0x3f) as usize] as char } else { '=' });
    }
    out
}

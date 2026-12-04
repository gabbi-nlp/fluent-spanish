use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Clone, Debug)]
pub struct Translation {
    pub english: String,
    pub lemma: String,
    pub pos: String,
    pub note: String,
}

const SYSTEM: &str = "You are a Spanish→English dictionary helping an English speaker study a Spanish church sermon. \
Given one Spanish word (exactly as it appears) and the sentence it came from, reply with ONLY minified JSON, no prose, no code fences. \
Schema: {\"english\":string,\"lemma\":string,\"pos\":string,\"note\":string}. \
english = the concise English meaning in THIS context. \
lemma = the dictionary base form (e.g. infinitive of a verb, singular of a noun). \
pos = part of speech in English (noun, verb, adjective, etc.). \
note = a short usage hint <= 12 words (conjugation, idiom, or religious sense); empty string if nothing useful.";

/// Translate a single Spanish word in context via the Claude Messages API.
pub fn translate_word(
    api_key: &str,
    model: &str,
    word: &str,
    context: &str,
) -> Result<Translation, String> {
    if api_key.trim().is_empty() {
        return Err("No Anthropic API key set. Add one in Settings.".to_string());
    }

    let user = format!("Word: {word}\nSentence: {context}");
    let body = serde_json::json!({
        "model": model,
        "max_tokens": 256,
        "system": SYSTEM,
        "messages": [{ "role": "user", "content": user }]
    });

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .json(&body)
        .send()
        .map_err(|e| format!("Network error contacting Claude: {e}"))?;

    let status = resp.status();
    let json: Value = resp
        .json()
        .map_err(|e| format!("Bad response from Claude: {e}"))?;

    if !status.is_success() {
        let msg = json
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
            .unwrap_or("unknown error");
        return Err(format!("Claude API error ({status}): {msg}"));
    }

    let text = json
        .get("content")
        .and_then(|c| c.as_array())
        .and_then(|arr| arr.iter().find_map(|b| b.get("text").and_then(|t| t.as_str())))
        .unwrap_or("")
        .trim()
        .to_string();

    parse_translation(&text)
        .ok_or_else(|| format!("Could not parse translation from Claude: {text}"))
}

/// Extract the JSON object from the model's reply (tolerant of stray text or
/// code fences) and map it to a Translation.
fn parse_translation(text: &str) -> Option<Translation> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    let slice = &text[start..=end];
    let v: Value = serde_json::from_str(slice).ok()?;
    let get = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    let english = get("english");
    if english.is_empty() {
        return None;
    }
    Some(Translation {
        english,
        lemma: get("lemma"),
        pos: get("pos"),
        note: get("note"),
    })
}

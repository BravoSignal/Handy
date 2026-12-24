//! Optional speech-to-text through Groq's hosted Whisper models, using the
//! user's own API key. A key without billing stays on Groq's free tier, which
//! rejects requests over its limits instead of charging for them.

use anyhow::{anyhow, bail, Context, Result};
use reqwest::multipart::{Form, Part};
use std::io::Cursor;
use std::time::Duration;

pub const BASE_URL: &str = "https://api.groq.com/openai/v1";
const MODEL: &str = "whisper-large-v3-turbo";
/// The translation endpoint doesn't offer the turbo model.
const TRANSLATION_MODEL: &str = "whisper-large-v3";
/// Groq's free-tier upload limit; about 13 minutes of 16 kHz mono audio.
const MAX_UPLOAD_BYTES: usize = 25_000_000;

/// What to ask for besides the audio.
#[derive(Debug, Default)]
pub struct Options {
    /// The spoken language, or `None` to let Whisper detect it.
    pub language: Option<String>,
    pub translate_to_english: bool,
    /// Spellings Whisper should prefer.
    pub custom_words: Vec<String>,
}

/// Transcribes 16 kHz mono samples.
pub async fn transcribe(
    base_url: &str,
    api_key: &str,
    samples: &[f32],
    options: &Options,
) -> Result<String> {
    let api_key = api_key.trim();
    if api_key.is_empty() {
        bail!("No Groq API key is set");
    }

    let wav = encode_wav(samples)?;
    if wav.len() > MAX_UPLOAD_BYTES {
        bail!("The recording is too long for Groq (limit is about 13 minutes)");
    }

    let file = Part::bytes(wav)
        .file_name("audio.wav")
        .mime_str("audio/wav")?;
    let mut form = Form::new()
        .part("file", file)
        .text("response_format", "json")
        .text("temperature", "0");

    let endpoint = if options.translate_to_english {
        form = form.text("model", TRANSLATION_MODEL);
        "audio/translations"
    } else {
        form = form.text("model", MODEL);
        if let Some(language) = &options.language {
            form = form.text("language", language.clone());
        }
        "audio/transcriptions"
    };
    if !options.custom_words.is_empty() {
        form = form.text("prompt", options.custom_words.join(", "));
    }

    let response = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()?
        .post(format!("{base_url}/{endpoint}"))
        .bearer_auth(api_key)
        .multipart(form)
        .send()
        .await
        .context("Could not reach Groq")?;

    let status = response.status();
    let body = response
        .text()
        .await
        .context("Could not read Groq's reply")?;
    if !status.is_success() {
        let message = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v["error"]["message"].as_str().map(str::to_string))
            .unwrap_or_default();
        bail!("Groq returned {status}: {message}");
    }

    serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| v["text"].as_str().map(|text| text.trim().to_string()))
        .ok_or_else(|| anyhow!("Groq's reply contained no text"))
}

fn encode_wav(samples: &[f32]) -> Result<Vec<u8>> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut buffer = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut buffer, spec)?;
    for sample in samples {
        writer.write_sample((sample * i16::MAX as f32) as i16)?;
    }
    writer.finalize()?;
    Ok(buffer.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    /// Answers one request with `reply` and returns what was asked.
    fn serve_once(status: &str, reply: &str) -> (String, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
            reply.len()
        );
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut chunk = [0; 4096];
            loop {
                let read = stream.read(&mut chunk).unwrap();
                request.extend_from_slice(&chunk[..read]);
                let text = String::from_utf8_lossy(&request);
                // The multipart body ends with its closing boundary.
                if read == 0 || text.ends_with("--\r\n") {
                    break;
                }
            }
            stream.write_all(response.as_bytes()).unwrap();
            String::from_utf8_lossy(&request).into_owned()
        });
        (url, server)
    }

    #[tokio::test]
    async fn transcribes_with_the_users_key_and_language() {
        let (url, server) = serve_once("200 OK", r#"{"text":" Hallo Welt. "}"#);
        let options = Options {
            language: Some("de".into()),
            custom_words: vec!["Handy".into()],
            ..Default::default()
        };

        let text = transcribe(&url, "test-key", &[0.0; 160], &options)
            .await
            .unwrap();

        assert_eq!(text, "Hallo Welt.");
        let request = server.join().unwrap();
        assert!(request.starts_with("POST /audio/transcriptions "));
        assert!(request.contains("authorization: Bearer test-key"));
        assert!(request.contains(MODEL));
        assert!(request.contains("name=\"language\"\r\n\r\nde\r\n"));
        assert!(request.contains("name=\"prompt\"\r\n\r\nHandy\r\n"));
    }

    #[tokio::test]
    async fn translation_uses_its_own_endpoint_and_model() {
        let (url, server) = serve_once("200 OK", r#"{"text":"Hello"}"#);
        let options = Options {
            language: Some("de".into()),
            translate_to_english: true,
            ..Default::default()
        };

        transcribe(&url, "test-key", &[0.0; 160], &options)
            .await
            .unwrap();

        let request = server.join().unwrap();
        assert!(request.starts_with("POST /audio/translations "));
        assert!(request.contains("name=\"model\"\r\n\r\nwhisper-large-v3\r\n"));
        assert!(!request.contains("name=\"language\""));
    }

    #[tokio::test]
    async fn a_rate_limit_is_reported() {
        let (url, server) = serve_once(
            "429 Too Many Requests",
            r#"{"error":{"message":"Rate limit reached"}}"#,
        );

        let error = transcribe(&url, "test-key", &[0.0; 160], &Options::default())
            .await
            .unwrap_err()
            .to_string();

        assert!(error.contains("429"));
        assert!(error.contains("Rate limit reached"));
        server.join().unwrap();
    }

    #[tokio::test]
    async fn a_missing_key_sends_nothing() {
        let error = transcribe("http://127.0.0.1:9", "  ", &[0.0], &Options::default())
            .await
            .unwrap_err();
        assert!(error.to_string().contains("API key"));
    }
}

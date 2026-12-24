//! Counts what Handy sends to Groq's Whisper, to show how much of the free
//! plan is left. Only this computer's requests are counted; the key's account
//! page has the exact numbers.

use log::warn;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;
use tauri_plugin_store::StoreExt;

const STORE_PATH: &str = "groq_usage.json";
const HOUR: i64 = 60 * 60;
const DAY: i64 = 24 * HOUR;
/// Groq's free plan for Whisper (console.groq.com/docs/rate-limits).
const HOUR_LIMIT_SECONDS: u32 = 1_800;
const DAY_LIMIT_SECONDS: u32 = 7_200;
const DAY_LIMIT_REQUESTS: u32 = 100;
/// Groq counts every request as at least this long.
const MINIMUM_SECONDS: f64 = 10.0;

#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
struct Request {
    at: i64,
    seconds: f64,
}

/// Use within the last hour and the last 24 hours, with the free limits.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Type)]
pub struct GroqUsage {
    pub hour_seconds: f64,
    pub hour_limit_seconds: u32,
    pub day_seconds: f64,
    pub day_limit_seconds: u32,
    pub day_requests: u32,
    pub day_limit_requests: u32,
}

fn summarize(requests: &[Request], now: i64) -> GroqUsage {
    let within = |window: i64| requests.iter().filter(move |r| r.at > now - window);
    GroqUsage {
        hour_seconds: within(HOUR).map(|r| r.seconds).sum(),
        hour_limit_seconds: HOUR_LIMIT_SECONDS,
        day_seconds: within(DAY).map(|r| r.seconds).sum(),
        day_limit_seconds: DAY_LIMIT_SECONDS,
        day_requests: within(DAY).count() as u32,
        day_limit_requests: DAY_LIMIT_REQUESTS,
    }
}

fn load(app: &AppHandle) -> Vec<Request> {
    app.store(crate::portable::store_path(STORE_PATH))
        .ok()
        .and_then(|store| store.get("requests"))
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

/// Remembers one transcribed recording.
pub fn record(app: &AppHandle, audio_seconds: f64) {
    let now = chrono::Utc::now().timestamp();
    let mut requests = load(app);
    requests.retain(|r| r.at > now - DAY);
    requests.push(Request {
        at: now,
        seconds: audio_seconds.max(MINIMUM_SECONDS),
    });
    match app.store(crate::portable::store_path(STORE_PATH)) {
        Ok(store) => store.set("requests", serde_json::json!(requests)),
        Err(e) => warn!("Could not save the Groq usage: {e}"),
    }
}

#[tauri::command]
#[specta::specta]
pub fn get_groq_usage(app: AppHandle) -> GroqUsage {
    summarize(&load(&app), chrono::Utc::now().timestamp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_each_window() {
        let now = 1_000_000;
        let request = |age: i64, seconds: f64| Request {
            at: now - age,
            seconds,
        };
        let usage = summarize(
            &[
                request(DAY + 1, 500.0),
                request(HOUR + 1, 60.0),
                request(5, 12.5),
            ],
            now,
        );

        assert_eq!(usage.hour_seconds, 12.5);
        assert_eq!(usage.day_seconds, 72.5);
        assert_eq!(usage.day_requests, 2);
    }
}

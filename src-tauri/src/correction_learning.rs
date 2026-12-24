//! Adds words to the dictionary when the user fixes them by hand right after a
//! dictation. For a short while after a paste, the text field is read through
//! the operating system's accessibility interface (Windows only). Nothing of
//! what is read leaves the computer or is stored, apart from the learned words.

#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use tauri::AppHandle;

/// Longest dictation and field (in words) worth comparing.
const MAX_DICTATION_WORDS: usize = 500;
const MAX_CHANGED_WORDS: usize = 3;
/// Less alike than this is a rewording ("Monday" to "Friday"), not a spelling
/// fix.
const MIN_SIMILARITY: f64 = 0.6;
/// Lower for terms with digits, which are written unlike they sound.
const MIN_SIMILARITY_WITH_DIGITS: f64 = 0.5;

fn bare(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphanumeric())
}

/// Whether the fixed word is a name or a term: worth teaching, and unlikely to
/// make the dictionary's fuzzy matching rewrite everyday words.
fn worth_learning(old: &str, new: &str, starts_sentence: bool) -> bool {
    let (old, new) = (bare(old), bare(new));
    let length = new.chars().count();
    if !(2..=50).contains(&length) || old == new || new.contains(['<', '>', '"']) {
        return false;
    }
    let inner_capital = new.chars().skip(1).any(char::is_uppercase);
    let digit = new.chars().any(|c| c.is_ascii_digit());
    if old.to_lowercase() == new.to_lowercase() {
        return inner_capital;
    }
    let joined = |text: &str| text.to_lowercase().split_whitespace().collect::<String>();
    let needed = if digit {
        MIN_SIMILARITY_WITH_DIGITS
    } else {
        MIN_SIMILARITY
    };
    if strsim::normalized_levenshtein(&joined(old), &joined(new)) < needed {
        return false;
    }
    let name = !starts_sentence && new.chars().next().is_some_and(char::is_uppercase);
    inner_capital || digit || name
}

/// The runs of words that differ, as ranges into `old` and `new`.
fn changed_runs(
    old: &[&str],
    new: &[&str],
) -> Vec<(std::ops::Range<usize>, std::ops::Range<usize>)> {
    // Longest common subsequence, filled from the end.
    let mut common = vec![vec![0u32; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            common[i][j] = if old[i] == new[j] {
                common[i + 1][j + 1] + 1
            } else {
                common[i + 1][j].max(common[i][j + 1])
            };
        }
    }

    let mut runs = Vec::new();
    let (mut i, mut j) = (0, 0);
    let (mut from_i, mut from_j) = (0, 0);
    while i < old.len() || j < new.len() {
        if i < old.len() && j < new.len() && old[i] == new[j] {
            if from_i < i || from_j < j {
                runs.push((from_i..i, from_j..j));
            }
            i += 1;
            j += 1;
            (from_i, from_j) = (i, j);
        } else if j >= new.len() || (i < old.len() && common[i + 1][j] >= common[i][j + 1]) {
            i += 1;
        } else {
            j += 1;
        }
    }
    if from_i < i || from_j < j {
        runs.push((from_i..i, from_j..j));
    }
    runs
}

/// Words the user fixed inside the pasted text, given the field right after the
/// paste (`before`) and later (`after`).
fn find_corrections(pasted: &str, before: &str, after: &str) -> Vec<String> {
    let pasted: Vec<&str> = pasted.split_whitespace().collect();
    let before: Vec<&str> = before.split_whitespace().collect();
    let after: Vec<&str> = after.split_whitespace().collect();
    if pasted.is_empty() || pasted.len() > MAX_DICTATION_WORDS || before.len() < pasted.len() {
        return Vec::new();
    }
    let Some(start) = (0..=before.len() - pasted.len())
        .rev()
        .find(|&i| before[i..i + pasted.len()] == pasted[..])
    else {
        return Vec::new();
    };
    // Only an edit inside the dictation counts: what preceded it must be as it
    // was, and what followed it is cut off again.
    let Some(rest) = after.strip_prefix(&before[..start]) else {
        return Vec::new();
    };
    let region = rest
        .strip_suffix(&before[start + pasted.len()..])
        .unwrap_or(rest);
    if region.len() > pasted.len() * 2 + 20 {
        return Vec::new();
    }

    let mut learned: Vec<String> = Vec::new();
    for (old, new) in changed_runs(&pasted, region) {
        if old.is_empty() || new.is_empty() || old.len() > MAX_CHANGED_WORDS {
            continue;
        }
        let mut pairs: Vec<(String, String, usize)> = Vec::new();
        // Words joined or split into others.
        if old.len() != new.len() && new.len() <= MAX_CHANGED_WORDS {
            pairs.push((
                pasted[old.clone()].join(" "),
                region[new.clone()].join(" "),
                new.start,
            ));
        }
        // Each word fixed on its own. At the end of the dictation, extra words
        // are what the user went on to type.
        if old.len() == new.len() || (old.end == pasted.len() && new.len() > old.len()) {
            pairs.extend(
                old.clone()
                    .zip(new.clone())
                    .map(|(i, j)| (pasted[i].to_string(), region[j].to_string(), j)),
            );
        }
        for (old, new, at) in pairs {
            let starts_sentence = at == 0 || region[at - 1].ends_with(['.', '!', '?', ':']);
            let word = bare(&new).to_string();
            if worth_learning(&old, &new, starts_sentence) && !learned.contains(&word) {
                learned.push(word);
            }
        }
    }
    learned
}

/// Watches the focused text field after `pasted` went into it, when the setting
/// is on.
pub fn watch(app: &AppHandle, pasted: String) {
    #[cfg(target_os = "windows")]
    if crate::settings::get_settings(app).learn_corrections {
        windows_field::watch(app.clone(), pasted);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (app, pasted);
}

#[cfg(target_os = "windows")]
mod windows_field {
    use super::find_corrections;
    use log::{debug, info};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;
    use tauri::{AppHandle, Emitter};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern,
        IUIAutomationValuePattern, UIA_TextPatternId, UIA_ValuePatternId,
    };

    const POLL: Duration = Duration::from_millis(500);
    /// 30 seconds.
    const POLLS: u32 = 60;
    const MAX_FIELD_CHARS: i32 = 100_000;

    /// The newest watch; older ones stop, so two never learn from one field.
    static NEWEST: AtomicU64 = AtomicU64::new(0);

    pub fn watch(app: AppHandle, pasted: String) {
        let this = NEWEST.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::spawn(move || {
            // SAFETY: paired with CoUninitialize below, after every COM object
            // made in `follow` has been dropped.
            if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
                return;
            }
            if let Err(e) = follow(&app, &pasted, this) {
                debug!("Could not watch the text field for corrections: {e}");
            }
            // SAFETY: see above.
            unsafe { CoUninitialize() };
        });
    }

    fn read(field: &IUIAutomationElement) -> windows::core::Result<String> {
        // SAFETY: plain UI Automation calls on a live element.
        unsafe {
            if let Ok(text) =
                field.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
            {
                return Ok(text.DocumentRange()?.GetText(MAX_FIELD_CHARS)?.to_string());
            }
            let value =
                field.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)?;
            Ok(value.CurrentValue()?.to_string())
        }
    }

    fn follow(app: &AppHandle, pasted: &str, this: u64) -> windows::core::Result<()> {
        // Give the target app time to show the pasted text.
        std::thread::sleep(POLL);
        // SAFETY: COM is initialized on this thread.
        let automation: IUIAutomation =
            unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)? };
        // SAFETY: plain UI Automation calls.
        let field = unsafe { automation.GetFocusedElement()? };
        if unsafe { field.CurrentIsPassword()? }.as_bool() {
            return Ok(());
        }
        let before = read(&field)?;

        let mut last = before.clone();
        // The latest text seen twice in a row, so never a half-typed word.
        let mut settled = before.clone();
        for _ in 0..POLLS {
            std::thread::sleep(POLL);
            if NEWEST.load(Ordering::SeqCst) != this {
                break;
            }
            let Ok(now) = read(&field) else { break };
            // An emptied field means the message was sent.
            if now.trim().is_empty() {
                break;
            }
            if now == last {
                settled.clone_from(&now);
            }
            last = now;
            // SAFETY: plain UI Automation calls on live elements.
            let focused = unsafe {
                let focused = automation.GetFocusedElement()?;
                automation.CompareElements(&field, &focused)?.as_bool()
            };
            if !focused {
                settled.clone_from(&last);
                break;
            }
        }

        learn(app, find_corrections(pasted, &before, &settled));
        Ok(())
    }

    fn learn(app: &AppHandle, words: Vec<String>) {
        let mut settings = crate::settings::get_settings(app);
        let new: Vec<String> = words
            .into_iter()
            .filter(|word| !settings.custom_words.contains(word))
            .collect();
        if new.is_empty() {
            return;
        }
        info!("Learned {} word(s) from a correction", new.len());
        settings.custom_words.extend(new);
        crate::settings::write_settings(app, settings);
        let _ = app.emit(
            "settings-changed",
            serde_json::json!({ "setting": "custom_words" }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn learned(pasted: &str, after: &str) -> Vec<String> {
        find_corrections(pasted, pasted, after)
    }

    #[test]
    fn a_fixed_name_is_learned() {
        assert_eq!(
            learned(
                "Send it to kiss concepts today.",
                "Send it to KISSconcepts today."
            ),
            ["KISSconcepts"]
        );
        assert_eq!(
            learned("I asked Jon about it", "I asked John about it"),
            ["John"]
        );
        assert_eq!(learned("Try GPT for today", "Try GPT4 today"), ["GPT4"]);
        assert_eq!(
            learned("open go high level", "open GoHighLevel"),
            ["GoHighLevel"]
        );
    }

    #[test]
    fn rewording_and_everyday_words_are_not_learned() {
        assert!(learned("See you Monday", "See you Friday at noon").is_empty());
        assert!(learned("their going home", "they're going home").is_empty());
        assert!(learned("hello there", "Hello there").is_empty());
        assert!(learned("It is done. Than we go", "It is done. Then we go").is_empty());
    }

    #[test]
    fn only_edits_inside_the_dictation_count() {
        let before = "Dear Jon, ask Ana tomorrow. Bye";
        // The word outside the dictation changed.
        assert!(find_corrections(
            "ask Ana tomorrow.",
            before,
            "Dear John, ask Ana tomorrow. Bye"
        )
        .is_empty());
        assert_eq!(
            find_corrections(
                "ask Ana tomorrow.",
                before,
                "Dear Jon, ask Anna tomorrow. Bye"
            ),
            ["Anna"]
        );
    }

    #[test]
    fn text_typed_afterwards_is_ignored() {
        assert_eq!(
            learned("ask Ana", "ask Anna and then some more words"),
            ["Anna"]
        );
        assert_eq!(learned("ask Ana", "ask Anna please"), ["Anna"]);
    }
}

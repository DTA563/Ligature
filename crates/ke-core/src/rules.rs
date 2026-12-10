//! Token skip heuristics, casing rules, contractions, snippets, and diacritics.

/// Maximum plain-text snippet expansion length.
pub const MAX_SNIPPET_CHARS: usize = 1024;

/// Returns `true` when `word` looks like a URL, email, path, number, code
/// identifier, or mid-sentence proper noun and must not be fuzzily corrected.
#[must_use]
pub fn should_skip_token(word: &str, at_sentence_start: bool) -> bool {
    let lower = word.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("www.") {
        return true;
    }

    if word.contains('@')
        || word.contains('/')
        || word.contains('\\')
        || word.contains('_')
        || word.starts_with('$')
        || word.starts_with('#')
    {
        return true;
    }

    if word.chars().any(|ch| ch.is_ascii_digit()) {
        return true;
    }

    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return true;
    };
    let rest: Vec<char> = chars.collect();

    // camelCase / mixed internal uppercase (e.g., camelCase, myVar).
    if first.is_lowercase() && rest.iter().any(|c| c.is_uppercase()) {
        return true;
    }

    // Capitalized proper noun mid-sentence (e.g., Adebayo, Lagos, Rust).
    if !at_sentence_start
        && first.is_uppercase()
        && !rest.is_empty()
        && rest.iter().all(|c| c.is_lowercase())
    {
        return true;
    }

    false
}

/// Fixes CapsLock-accident casing such as `tODAY` -> `Today`.
#[must_use]
pub fn fix_capslock_accident(word: &str) -> Option<String> {
    let mut chars = word.chars();
    let first = chars.next()?;
    if !first.is_alphabetic() || !first.is_lowercase() {
        return None;
    }

    let rest: Vec<char> = chars.collect();
    if rest.len() < 2 || !rest.iter().all(|c| c.is_alphabetic() && c.is_uppercase()) {
        return None;
    }

    let mut out = String::with_capacity(word.len());
    for ch in first.to_uppercase() {
        out.push(ch);
    }
    for ch in rest {
        for lc in ch.to_lowercase() {
            out.push(lc);
        }
    }
    Some(out)
}

/// High-confidence contractions and standalone `"i"` fix.
#[must_use]
pub fn explicit_contraction(lower: &str) -> Option<&'static str> {
    match lower {
        "i" => Some("I"),
        "im" => Some("I'm"),
        "ive" => Some("I've"),
        "ill" => None, // Ambiguous with real English word "ill".
        "dont" => Some("don't"),
        "cant" => Some("can't"),
        "wont" => Some("won't"),
        "didnt" => Some("didn't"),
        "doesnt" => Some("doesn't"),
        "isnt" => Some("isn't"),
        "arent" => Some("aren't"),
        "wasnt" => Some("wasn't"),
        "werent" => Some("weren't"),
        "havent" => Some("haven't"),
        "hasnt" => Some("hasn't"),
        "wouldnt" => Some("wouldn't"),
        "couldnt" => Some("couldn't"),
        "shouldnt" => Some("shouldn't"),
        "youre" => Some("you're"),
        "theyre" => Some("they're"),
        "weve" => Some("we've"),
        _ => None,
    }
}

/// Applies the casing pattern of `typed` onto `replacement` while respecting
/// canonical uppercase tokens like `"I"` and `"I'm"`.
#[must_use]
pub fn apply_case_like(typed: &str, replacement: &str) -> String {
    if replacement.starts_with('I') && (replacement == "I" || replacement.starts_with("I'")) {
        return replacement.to_string();
    }

    let typed_chars: Vec<char> = typed.chars().collect();
    if typed_chars.len() >= 2
        && typed_chars.iter().any(|c| c.is_alphabetic())
        && typed_chars
            .iter()
            .filter(|c| c.is_alphabetic())
            .all(|c| c.is_uppercase())
    {
        return replacement.to_uppercase();
    }

    if typed_chars.first().is_some_and(|c| c.is_uppercase()) {
        return capitalize_first(replacement);
    }

    replacement.to_string()
}

/// Uppercases the first character of `word`.
#[must_use]
pub fn capitalize_first(word: &str) -> String {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(word.len());
    for uc in first.to_uppercase() {
        out.push(uc);
    }
    out.push_str(chars.as_str());
    out
}

/// Expands plain-text snippet templates with `{date}`, `{time}`, and optional
/// `{clipboard}` (only on explicit trigger and never in password fields).
#[must_use]
pub fn expand_snippet(
    template: &str,
    allow_vars: bool,
    date: &str,
    time: &str,
    clipboard: Option<&str>,
    is_password: bool,
) -> String {
    let expanded = if allow_vars {
        let clip = if is_password {
            ""
        } else {
            clipboard.unwrap_or("")
        };
        template
            .replace("{date}", date)
            .replace("{time}", time)
            .replace("{clipboard}", clip)
    } else {
        template.to_string()
    };

    expanded.chars().take(MAX_SNIPPET_CHARS).collect()
}

/// Optional Yoruba/Igbo dot-below diacritic shortcut helper (`o.` -> `ọ`, etc.).
#[must_use]
pub fn apply_diacritic_shortcut(word: &str) -> Option<String> {
    if word.len() < 2 || !word.ends_with('.') {
        return None;
    }

    let prefix = &word[..word.len() - 1];
    let mut chars: Vec<char> = prefix.chars().collect();
    let last = chars.last_mut()?;
    let mapped = match *last {
        'o' => 'ọ',
        'O' => 'Ọ',
        'e' => 'ẹ',
        'E' => 'Ẹ',
        's' => 'ṣ',
        'S' => 'Ṣ',
        'i' => 'ị',
        'I' => 'Ị',
        'u' => 'ụ',
        'U' => 'Ụ',
        'n' => 'ṅ',
        'N' => 'Ṅ',
        _ => return None,
    };
    *last = mapped;
    Some(chars.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_code_urls_emails_paths_and_proper_nouns() {
        assert!(should_skip_token("https://ligature.app", false));
        assert!(should_skip_token("david@example.com", false));
        assert!(should_skip_token("C:\\Users\\david", false));
        assert!(should_skip_token("snake_case", false));
        assert!(should_skip_token("camelCase", false));
        assert!(should_skip_token("v2", false));
        assert!(should_skip_token("Adebayo", false));
        assert!(!should_skip_token("teh", false));
        assert!(!should_skip_token("Teh", true));
    }

    #[test]
    fn capslock_and_diacritic_helpers_work() {
        assert_eq!(fix_capslock_accident("tODAY").as_deref(), Some("Today"));
        assert_eq!(fix_capslock_accident("today"), None);

        assert_eq!(apply_diacritic_shortcut("o.").as_deref(), Some("ọ"));
        assert_eq!(apply_diacritic_shortcut("s.").as_deref(), Some("ṣ"));
        assert_eq!(apply_diacritic_shortcut("O.").as_deref(), Some("Ọ"));
        assert_eq!(apply_diacritic_shortcut("a."), None);
    }

    #[test]
    fn snippet_blocks_clipboard_in_password_context() {
        let safe = expand_snippet(
            "date={date} clip={clipboard}",
            true,
            "2026-12-02",
            "00:45",
            Some("secret-token"),
            false,
        );
        assert_eq!(safe, "date=2026-12-02 clip=secret-token");

        let blocked = expand_snippet(
            "date={date} clip={clipboard}",
            true,
            "2026-12-02",
            "00:45",
            Some("secret-token"),
            true,
        );
        assert_eq!(blocked, "date=2026-12-02 clip=");
    }
}

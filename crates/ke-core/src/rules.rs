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
        && rest.iter().all(|c| !c.is_uppercase())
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

/// High-confidence contractions (missing apostrophe or lowercase `i` forms).
///
/// Intentionally excludes ambiguous real English words (`ill`, `id`, `its`,
/// `were`, `well`, `hell`, `shell`, `wed`, `shed`, `lets`).
#[must_use]
pub fn explicit_contraction(lower: &str) -> Option<&'static str> {
    match lower {
        // Standalone pronoun & lowercase `i` contractions
        "i" => Some("I"),
        "im" | "i'm" => Some("I'm"),
        "ive" | "i've" => Some("I've"),
        "i'll" => Some("I'll"),
        "i'd" => Some("I'd"),

        // Negatives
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
        "hadnt" => Some("hadn't"),
        "wouldnt" => Some("wouldn't"),
        "couldnt" => Some("couldn't"),
        "shouldnt" => Some("shouldn't"),
        "mustnt" => Some("mustn't"),
        "neednt" => Some("needn't"),
        "aint" => Some("ain't"),

        // Pronouns & adverbs
        "youre" => Some("you're"),
        "youve" => Some("you've"),
        "youd" => Some("you'd"),
        "youll" => Some("you'll"),
        "theyre" => Some("they're"),
        "theyve" => Some("they've"),
        "theyd" => Some("they'd"),
        "theyll" => Some("they'll"),
        "weve" => Some("we've"),
        "yall" => Some("y'all"),
        "thats" => Some("that's"),
        "thatll" => Some("that'll"),
        "thatd" => Some("that'd"),
        "whats" => Some("what's"),
        "whatll" => Some("what'll"),
        "whatre" => Some("what're"),
        "whos" => Some("who's"),
        "wholl" => Some("who'll"),
        "whod" => Some("who'd"),
        "whove" => Some("who've"),
        "wheres" => Some("where's"),
        "whered" => Some("where'd"),
        "heres" => Some("here's"),
        "theres" => Some("there's"),
        "therell" => Some("there'll"),
        "thered" => Some("there'd"),
        "hows" => Some("how's"),
        "howd" => Some("how'd"),
        "whens" => Some("when's"),
        "whys" => Some("why's"),
        "itll" => Some("it'll"),
        "itd" => Some("it'd"),
        "shes" => Some("she's"),
        "hes" => Some("he's"),

        // Modal + have
        "shouldve" => Some("should've"),
        "couldve" => Some("could've"),
        "wouldve" => Some("would've"),
        "mightve" => Some("might've"),
        "mustve" => Some("must've"),

        // Miscellaneous unambiguous forms
        "oclock" => Some("o'clock"),
        "maam" => Some("ma'am"),
        _ => None,
    }
}

/// Unambiguous two-word run-on fixes (e.g., `alot` -> `a lot`, `thankyou` -> `thank you`).
#[must_use]
pub fn explicit_split_word(lower: &str) -> Option<&'static str> {
    match lower {
        "alot" => Some("a lot"),
        "atleast" => Some("at least"),
        "incase" => Some("in case"),
        "thankyou" => Some("thank you"),
        "aswell" => Some("as well"),
        "infact" => Some("in fact"),
        "eachother" => Some("each other"),
        "nevermind" => Some("never mind"),
        "highschool" => Some("high school"),
        "noone" => Some("no one"),
        "inspite" => Some("in spite"),
        "abit" => Some("a bit"),
        "infront" => Some("in front"),
        "alittle" => Some("a little"),
        "ofcourse" => Some("of course"),
        "eventhough" => Some("even though"),
        "rightnow" => Some("right now"),
        "sortof" => Some("sort of"),
        "kindof" => Some("kind of"),
        "outof" => Some("out of"),
        "goodmorning" => Some("good morning"),
        "goodnight" => Some("good night"),
        "goodafternoon" => Some("good afternoon"),
        "bestfriend" => Some("best friend"),
        "everytime" => Some("every time"),
        _ => None,
    }
}

/// High-precision contextual real-word slip fixes guarded strictly by
/// `word_follows_space` so punctuation-separated clauses (`"better, then"`) are untouched.
#[must_use]
pub fn contextual_word_fix(
    lower: &str,
    prev_word: Option<&str>,
    word_follows_space: bool,
) -> Option<&'static str> {
    if !word_follows_space {
        return None;
    }
    let prev = prev_word?;
    match lower {
        "then"
            if matches!(
                prev,
                "better"
                    | "more"
                    | "less"
                    | "rather"
                    | "other"
                    | "greater"
                    | "higher"
                    | "lower"
                    | "bigger"
                    | "smaller"
                    | "faster"
                    | "slower"
                    | "earlier"
                    | "later"
                    | "older"
                    | "younger"
                    | "worse"
                    | "further"
                    | "farther"
                    | "longer"
                    | "shorter"
                    | "stronger"
                    | "weaker"
                    | "easier"
                    | "harder"
                    | "closer"
                    | "cheaper"
                    | "richer"
                    | "smarter"
            ) =>
        {
            Some("than")
        }
        "form"
            if matches!(
                prev,
                "away"
                    | "apart"
                    | "aside"
                    | "heard"
                    | "coming"
                    | "borrowed"
                    | "recovering"
                    | "suffering"
                    | "far"
                    | "escaped"
                    | "prevented"
                    | "protected"
                    | "returned"
            ) =>
        {
            Some("from")
        }
        "of" if matches!(prev, "should" | "could" | "would" | "must" | "might") => Some("have"),
        _ => None,
    }
}

/// Returns `true` if `lower` is a standard English apostrophe contraction.
#[must_use]
pub fn is_known_apostrophe_contraction(lower: &str) -> bool {
    matches!(
        lower,
        "i'm"
            | "i've"
            | "i'll"
            | "i'd"
            | "don't"
            | "can't"
            | "won't"
            | "didn't"
            | "doesn't"
            | "isn't"
            | "aren't"
            | "wasn't"
            | "weren't"
            | "haven't"
            | "hasn't"
            | "hadn't"
            | "wouldn't"
            | "couldn't"
            | "shouldn't"
            | "mustn't"
            | "needn't"
            | "shan't"
            | "ain't"
            | "it's"
            | "it'll"
            | "it'd"
            | "let's"
            | "you're"
            | "you've"
            | "you'll"
            | "you'd"
            | "we're"
            | "we've"
            | "we'll"
            | "we'd"
            | "they're"
            | "they've"
            | "they'll"
            | "they'd"
            | "he's"
            | "he'll"
            | "he'd"
            | "she's"
            | "she'll"
            | "she'd"
            | "that's"
            | "that'll"
            | "that'd"
            | "what's"
            | "what'll"
            | "what're"
            | "who's"
            | "who'll"
            | "who'd"
            | "who've"
            | "where's"
            | "where'd"
            | "here's"
            | "there's"
            | "there'll"
            | "there'd"
            | "how's"
            | "how'd"
            | "when's"
            | "why's"
            | "should've"
            | "could've"
            | "would've"
            | "might've"
            | "must've"
            | "y'all"
            | "o'clock"
            | "ma'am"
    )
}

/// Returns `true` if `lower` can start a semicolon-for-apostrophe contraction typo
/// (e.g., `don` in `don;t`, `it` in `it;s`, `i` in `i;m`, `let` in `let;s`).
#[must_use]
pub fn is_contraction_stem(lower: &str) -> bool {
    matches!(
        lower,
        "i" | "don"
            | "can"
            | "won"
            | "didn"
            | "doesn"
            | "isn"
            | "aren"
            | "wasn"
            | "weren"
            | "haven"
            | "hasn"
            | "hadn"
            | "wouldn"
            | "couldn"
            | "shouldn"
            | "mustn"
            | "needn"
            | "shan"
            | "ain"
            | "it"
            | "let"
            | "you"
            | "we"
            | "they"
            | "he"
            | "she"
            | "that"
            | "what"
            | "who"
            | "where"
            | "here"
            | "there"
            | "how"
            | "when"
            | "why"
            | "should"
            | "could"
            | "would"
            | "might"
            | "must"
            | "y"
            | "o"
            | "ma"
    )
}

/// Fixes semicolon-for-apostrophe typos such as `don;t` -> `don't`, `it;s` -> `it's`,
/// `i;m` -> `I'm`, and `let;s` -> `let's`.
#[must_use]
pub fn fix_semicolon_contraction(stem: &str, suffix: &str) -> Option<String> {
    if stem.is_empty() || suffix.is_empty() {
        return None;
    }
    if !stem.chars().all(|c| c.is_ascii_alphabetic())
        || !suffix.chars().all(|c| c.is_ascii_alphabetic())
    {
        return None;
    }
    let joined_lower = format!("{}'{}", stem.to_lowercase(), suffix.to_lowercase());
    if !is_known_apostrophe_contraction(&joined_lower) {
        return None;
    }
    let canonical = if let Some(explicit) = explicit_contraction(&joined_lower) {
        explicit.to_string()
    } else {
        joined_lower
    };
    let typed = format!("{stem};{suffix}");
    Some(apply_case_like(&typed, &canonical))
}

/// Resolves context-dependent contractions such as `"lets"` -> `"let's"` while
/// leaving verb usages like `"he lets"` untouched.
#[must_use]
pub fn contextual_contraction(
    lower: &str,
    prev_word: Option<&str>,
    at_sentence_start: bool,
) -> Option<&'static str> {
    if lower == "lets" {
        if at_sentence_start {
            return Some("let's");
        }
        if let Some(prev) = prev_word {
            if matches!(
                prev,
                "so" | "ok"
                    | "okay"
                    | "now"
                    | "then"
                    | "please"
                    | "come"
                    | "hey"
                    | "alright"
                    | "well"
                    | "and"
                    | "but"
                    | "just"
                    | "first"
                    | "actually"
                    | "honestly"
            ) {
                return Some("let's");
            }
        }
    }
    None
}

/// Canonical proper-noun capitalisation for unambiguous days, months, languages,
/// countries, major cities, Nigerian locations, and holidays.
///
/// Explicitly excludes ambiguous common nouns (`windows`, `apple`, `march`,
/// `may`, `august`, `china`, `turkey`).
#[must_use]
pub fn canonical_capitalisation(lower: &str) -> Option<&'static str> {
    match lower {
        // Days of the week
        "monday" => Some("Monday"),
        "tuesday" => Some("Tuesday"),
        "wednesday" => Some("Wednesday"),
        "thursday" => Some("Thursday"),
        "friday" => Some("Friday"),
        "saturday" => Some("Saturday"),
        "sunday" => Some("Sunday"),

        // Unambiguous months (excluding march, may, august)
        "january" => Some("January"),
        "february" => Some("February"),
        "april" => Some("April"),
        "june" => Some("June"),
        "july" => Some("July"),
        "september" => Some("September"),
        "october" => Some("October"),
        "november" => Some("November"),
        "december" => Some("December"),

        // Languages
        "english" => Some("English"),
        "french" => Some("French"),
        "spanish" => Some("Spanish"),
        "yoruba" => Some("Yoruba"),
        "igbo" => Some("Igbo"),
        "hausa" => Some("Hausa"),
        "pidgin" => Some("Pidgin"),

        // Countries, regions, nationalities
        "nigeria" => Some("Nigeria"),
        "nigerian" => Some("Nigerian"),
        "nigerians" => Some("Nigerians"),
        "africa" => Some("Africa"),
        "african" => Some("African"),
        "america" => Some("America"),
        "american" => Some("American"),
        "britain" => Some("Britain"),
        "british" => Some("British"),
        "europe" => Some("Europe"),
        "european" => Some("European"),
        "ghana" => Some("Ghana"),
        "kenya" => Some("Kenya"),

        // Major & Nigerian cities / districts
        "london" => Some("London"),
        "lagos" => Some("Lagos"),
        "abuja" => Some("Abuja"),
        "ibadan" => Some("Ibadan"),
        "kano" => Some("Kano"),
        "enugu" => Some("Enugu"),
        "kaduna" => Some("Kaduna"),
        "calabar" => Some("Calabar"),
        "warri" => Some("Warri"),
        "abeokuta" => Some("Abeokuta"),
        "ilorin" => Some("Ilorin"),
        "asaba" => Some("Asaba"),
        "owerri" => Some("Owerri"),
        "akure" => Some("Akure"),
        "osogbo" => Some("Osogbo"),
        "lekki" => Some("Lekki"),
        "ikoyi" => Some("Ikoyi"),
        "ikeja" => Some("Ikeja"),
        "surulere" => Some("Surulere"),
        "yaba" => Some("Yaba"),

        // Holidays
        "christmas" => Some("Christmas"),
        "easter" => Some("Easter"),
        "ramadan" => Some("Ramadan"),
        "eid" => Some("Eid"),
        _ => None,
    }
}

/// Applies the casing pattern of `typed` onto `replacement` while respecting
/// canonical uppercase tokens like `"I"` and `"I'm"`.
#[must_use]
pub fn apply_case_like(typed: &str, replacement: &str) -> String {
    let typed_chars: Vec<char> = typed.chars().collect();
    let is_all_caps = typed_chars.iter().filter(|c| c.is_alphabetic()).count() >= 2
        && typed_chars
            .iter()
            .filter(|c| c.is_alphabetic())
            .all(|c| c.is_uppercase());

    if is_all_caps {
        return replacement.to_uppercase();
    }

    if replacement.starts_with('I') && (replacement == "I" || replacement.starts_with("I'")) {
        return replacement.to_string();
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

/// Computes the English weekday name for a `YYYY-MM-DD` date string via Sakamoto's algorithm.
fn weekday_from_iso_date(date: &str) -> &'static str {
    let mut parts = date.split('-');
    let (Some(y_str), Some(m_str), Some(d_str)) = (parts.next(), parts.next(), parts.next()) else {
        return "";
    };
    let (Ok(mut y), Ok(m), Ok(d)) = (
        y_str.parse::<i32>(),
        m_str.parse::<usize>(),
        d_str.parse::<i32>(),
    ) else {
        return "";
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return "";
    }
    const OFFSETS: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    if m < 3 {
        y -= 1;
    }
    let idx = (y + y / 4 - y / 100 + y / 400 + OFFSETS[m - 1] + d).rem_euclid(7);
    match idx {
        0 => "Sunday",
        1 => "Monday",
        2 => "Tuesday",
        3 => "Wednesday",
        4 => "Thursday",
        5 => "Friday",
        _ => "Saturday",
    }
}

/// Expands plain-text snippet templates with `{date}`, `{isodate}`, `{time}`,
/// `{day}`, `{year}`, and optional `{clipboard}` (only on explicit trigger and
/// never in password fields).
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
        let year = if date.len() >= 4 && date.bytes().take(4).all(|b| b.is_ascii_digit()) {
            &date[..4]
        } else {
            ""
        };
        let day = weekday_from_iso_date(date);
        template
            .replace("{date}", date)
            .replace("{isodate}", date)
            .replace("{time}", time)
            .replace("{day}", day)
            .replace("{year}", year)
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
    fn semicolon_contractions_and_canonical_caps_work() {
        assert_eq!(
            fix_semicolon_contraction("don", "t").as_deref(),
            Some("don't")
        );
        assert_eq!(
            fix_semicolon_contraction("Don", "t").as_deref(),
            Some("Don't")
        );
        assert_eq!(
            fix_semicolon_contraction("it", "s").as_deref(),
            Some("it's")
        );
        assert_eq!(fix_semicolon_contraction("i", "m").as_deref(), Some("I'm"));
        assert_eq!(fix_semicolon_contraction("I", "m").as_deref(), Some("I'm"));
        assert_eq!(
            fix_semicolon_contraction("let", "s").as_deref(),
            Some("let's")
        );
        assert_eq!(fix_semicolon_contraction("foo", "bar"), None);

        assert_eq!(
            contextual_contraction("lets", Some("so"), false),
            Some("let's")
        );
        assert_eq!(contextual_contraction("lets", None, true), Some("let's"));
        assert_eq!(contextual_contraction("lets", Some("he"), false), None);

        assert_eq!(canonical_capitalisation("monday"), Some("Monday"));
        assert_eq!(canonical_capitalisation("january"), Some("January"));
        assert_eq!(canonical_capitalisation("nigeria"), Some("Nigeria"));
        assert_eq!(canonical_capitalisation("lagos"), Some("Lagos"));
        assert_eq!(canonical_capitalisation("english"), Some("English"));
        assert_eq!(canonical_capitalisation("may"), None);
        assert_eq!(canonical_capitalisation("march"), None);
        assert_eq!(canonical_capitalisation("august"), None);
        assert_eq!(canonical_capitalisation("windows"), None);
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

    #[test]
    fn split_words_contextual_fixes_and_rich_snippet_vars_work() {
        assert_eq!(explicit_split_word("alot"), Some("a lot"));
        assert_eq!(explicit_split_word("atleast"), Some("at least"));
        assert_eq!(explicit_split_word("incase"), Some("in case"));
        assert_eq!(explicit_split_word("thankyou"), Some("thank you"));
        assert_eq!(explicit_split_word("about"), None);

        assert_eq!(
            contextual_word_fix("then", Some("better"), true),
            Some("than")
        );
        assert_eq!(contextual_word_fix("then", Some("better"), false), None);
        assert_eq!(
            contextual_word_fix("form", Some("away"), true),
            Some("from")
        );
        assert_eq!(contextual_word_fix("form", Some("different"), true), None);
        assert_eq!(
            contextual_word_fix("of", Some("should"), true),
            Some("have")
        );

        let expanded = expand_snippet(
            "{isodate} {day} {year} {time}",
            true,
            "2026-12-27",
            "21:41",
            None,
            false,
        );
        assert_eq!(expanded, "2026-12-27 Sunday 2026 21:41");
    }
}

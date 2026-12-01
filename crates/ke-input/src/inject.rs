//! Pure, OS-independent atomic edit sequence builder.
//!
//! Converts an [`EditPlan`] into a contiguous list of synthetic key-down and
//! key-up events (`Backspace` deletions followed by UTF-16 `Unicode` units)
//! that [`crate::windows::inject`] dispatches in a single `SendInput` batch.

use ke_core::EditPlan;

/// One synthetic keyboard event in an atomic replacement batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntheticKey {
    BackspaceDown,
    BackspaceUp,
    UnicodeDown(u16),
    UnicodeUp(u16),
}

/// Builds the contiguous sequence of synthetic down/up events for `plan`.
#[must_use]
pub fn build_edit_sequence(plan: &EditPlan) -> Vec<SyntheticKey> {
    let utf16_units: Vec<u16> = plan.insert_text.encode_utf16().collect();
    let mut seq = Vec::with_capacity((plan.delete_n + utf16_units.len()) * 2);

    for _ in 0..plan.delete_n {
        seq.push(SyntheticKey::BackspaceDown);
        seq.push(SyntheticKey::BackspaceUp);
    }

    for unit in utf16_units {
        seq.push(SyntheticKey::UnicodeDown(unit));
        seq.push(SyntheticKey::UnicodeUp(unit));
    }

    seq
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_backspaces_before_unicode_units() {
        let plan = EditPlan {
            delete_n: 4,
            insert_text: String::from("the "),
        };
        let seq = build_edit_sequence(&plan);

        assert_eq!(seq.len(), 2 * (4 + 4));
        assert_eq!(
            &seq[..8],
            &[
                SyntheticKey::BackspaceDown,
                SyntheticKey::BackspaceUp,
                SyntheticKey::BackspaceDown,
                SyntheticKey::BackspaceUp,
                SyntheticKey::BackspaceDown,
                SyntheticKey::BackspaceUp,
                SyntheticKey::BackspaceDown,
                SyntheticKey::BackspaceUp,
            ]
        );
        assert_eq!(
            &seq[8..],
            &[
                SyntheticKey::UnicodeDown(b't' as u16),
                SyntheticKey::UnicodeUp(b't' as u16),
                SyntheticKey::UnicodeDown(b'h' as u16),
                SyntheticKey::UnicodeUp(b'h' as u16),
                SyntheticKey::UnicodeDown(b'e' as u16),
                SyntheticKey::UnicodeUp(b'e' as u16),
                SyntheticKey::UnicodeDown(b' ' as u16),
                SyntheticKey::UnicodeUp(b' ' as u16),
            ]
        );
    }

    #[test]
    fn encodes_yoruba_diacritics_and_surrogate_pairs_to_utf16() {
        let plan = EditPlan {
            delete_n: 2,
            insert_text: String::from("ọṣ😀"),
        };
        let seq = build_edit_sequence(&plan);
        let expected_units: Vec<u16> = "ọṣ😀".encode_utf16().collect();
        // 'ọ' (1) + 'ṣ' (1) + '😀' (2 UTF-16 surrogates) = 4 units.
        assert_eq!(expected_units.len(), 4);
        assert_eq!(seq.len(), 2 * (2 + 4));
        assert_eq!(seq[4], SyntheticKey::UnicodeDown(expected_units[0]));
        assert_eq!(seq[5], SyntheticKey::UnicodeUp(expected_units[0]));
        assert_eq!(seq[10], SyntheticKey::UnicodeDown(expected_units[3]));
        assert_eq!(seq[11], SyntheticKey::UnicodeUp(expected_units[3]));
    }
}

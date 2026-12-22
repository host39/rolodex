use caseless::default_case_fold_str;

use crate::error::{Outcome, invalid};

/// The form in which texts are compared.
pub fn fold(text: &str) -> String {
    default_case_fold_str(text)
}

/// Like [`fold`], without the space around the text.
pub fn key(text: &str) -> String {
    fold(text.trim())
}

pub fn digits(number: &str) -> String {
    number.chars().filter(char::is_ascii_digit).collect()
}

/// Characters that hide or reorder what stands next to them. Joiners stay allowed, because names
/// and emoji need them.
fn is_deceptive(character: char) -> bool {
    matches!(character,
        '\u{2028}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}' | '\u{E000}'..='\u{F8FF}')
}

pub fn check_text(what: &str, text: &str, limit: usize) -> Outcome<()> {
    check(what, text, limit, false)
}

pub fn check_paragraphs(what: &str, text: &str, limit: usize) -> Outcome<()> {
    check(what, text, limit, true)
}

fn check(what: &str, text: &str, limit: usize, lines: bool) -> Outcome<()> {
    if text.trim().is_empty() {
        return Err(invalid(format!("{what} Cannot Be Empty")));
    }
    if text.chars().count() > limit {
        return Err(invalid(format!("{what} Is Longer Than {limit} Characters")));
    }
    let refused = |character: char| {
        let line = lines && matches!(character, '\r' | '\n' | '\t');
        (character.is_control() && !line) || is_deceptive(character)
    };
    if text.chars().any(refused) {
        return Err(invalid(format!(
            "{what} Has Characters That Cannot Be Shown"
        )));
    }
    Ok(())
}

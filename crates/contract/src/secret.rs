//! Which fields must never have their text read. One list for every driver.

/// Words in a field name that mean its text must never be read.
const SECRET_WORDS: [&str; 8] = [
    "password",
    "passcode",
    "passphrase",
    "otp",
    "pin",
    "cvv",
    "cvc",
    "card number",
];

/// True when a field's name says it holds a password, OTP, PIN or card number.
pub fn is_secret_name(name: &str) -> bool {
    let name = name.to_lowercase();
    // Whole words only, so "pin" does not match "Spinner".
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).collect();
    let spaced = format!(" {} ", words.join(" "));
    SECRET_WORDS
        .iter()
        .any(|word| spaced.contains(&format!(" {word} ")))
}

/// True when a field's whole text is shaped like a payment card number.
/// This catches card fields that have no label at all.
// shortcut: whole field only, and no unlabelled OTP or PIN; scan inside longer
// text when screenshots or page text reach a model.
pub fn is_secret_value(value: &str) -> bool {
    let mut digits = Vec::new();
    for c in value.trim().chars() {
        match c.to_digit(10) {
            Some(digit) => digits.push(digit),
            None if c == ' ' || c == '-' => {}
            None => return false,
        }
    }
    // The Luhn check digit that every card number carries.
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &d)| match i % 2 {
            0 => d,
            _ if d > 4 => d * 2 - 9,
            _ => d * 2,
        })
        .sum();
    (13..=19).contains(&digits.len()) && sum.is_multiple_of(10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_numbers_by_value() {
        for value in [
            "4111111111111111",
            "4111 1111 1111 1111",
            "3782-822463-10005",
        ] {
            assert!(is_secret_value(value), "{value}");
        }
        for value in [
            "4111111111111112",
            "9876543210",
            "",
            "order 4111111111111111",
        ] {
            assert!(!is_secret_value(value), "{value}");
        }
    }

    #[test]
    fn whole_words_only() {
        for name in ["Password:", "Enter OTP", "Card number", "CVV", "UPI PIN"] {
            assert!(is_secret_name(name), "{name}");
        }
        for name in ["Spinner", "Search", "Pinned tabs", "File name"] {
            assert!(!is_secret_name(name), "{name}");
        }
    }
}

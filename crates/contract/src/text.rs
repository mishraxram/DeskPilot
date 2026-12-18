//! Cleans, caps and redacts the plain page text a driver reports.

use crate::screen::{Element, ElementId};
use crate::secret::{has_card_number, is_secret_name};

/// What a text element says instead of a secret.
pub const REDACTED: &str = "[redacted]";

// shortcut: fixed caps chosen without eval numbers; tune them when evals read page text.
const MAX_ITEMS: usize = 200;
const MAX_CHARS: usize = 500;
const MAX_BYTES: usize = 16 * 1024;

/// One line of plain words: no line breaks or embedded-object marks.
fn clean(raw: &str) -> String {
    let spaced = raw.replace('\u{fffc}', " ");
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// True when page text mentions a password, OTP, PIN or card, or holds a card number.
pub fn is_secret_text(raw: &str) -> bool {
    let text = clean(raw);
    is_secret_name(&text) || has_card_number(&text)
}

/// Adds the page's text after the controls, so text never takes a control's place.
/// Text is cleaned, redacted and capped, and each id stays equal to its position.
/// `nodes` holds the driver's live object for each element. True when text was cut.
pub fn append_text<N>(
    page: Vec<(Element, N)>,
    elements: &mut Vec<Element>,
    nodes: &mut Vec<N>,
) -> bool {
    let mut budget = TextBudget::default();
    for (mut element, node) in page {
        let Some(name) = budget.take(&element.name) else {
            continue;
        };
        element.name = match element.secret {
            true => REDACTED.to_owned(),
            false => name,
        };
        element.id = ElementId(elements.len() as u32);
        elements.push(element);
        nodes.push(node);
    }
    budget.cut
}

/// How much page text one observation has taken so far.
#[derive(Default)]
struct TextBudget {
    items: usize,
    bytes: usize,
    cut: bool,
}

impl TextBudget {
    /// The text to report, or None when it is empty or over the limit.
    fn take(&mut self, raw: &str) -> Option<String> {
        let mut text = clean(raw);
        if text.is_empty() {
            return None;
        }
        // Scanned whole, so a cut can never hide part of a card number from the scan.
        if is_secret_text(&text) {
            text = REDACTED.to_owned();
        } else if let Some((end, _)) = text.char_indices().nth(MAX_CHARS) {
            text.truncate(end);
            self.cut = true;
        }
        if self.items == MAX_ITEMS || self.bytes + text.len() > MAX_BYTES {
            self.cut = true;
            return None;
        }
        self.items += 1;
        self.bytes += text.len();
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::Role;

    fn item(name: &str, secret: bool) -> (Element, ()) {
        let element = Element {
            id: ElementId(99),
            role: Role::Text,
            name: name.into(),
            value: None,
            path: Vec::new(),
            bounds: None,
            secret,
            enabled: false,
            focused: false,
        };
        (element, ())
    }

    #[test]
    fn text_goes_after_the_controls_with_ids_equal_to_positions() {
        let mut elements = vec![item("OK", false).0];
        let mut nodes = vec![()];
        let page = vec![
            item(" ", false),
            item("Saved", false),
            item("hunter2", true),
        ];
        assert!(!append_text(page, &mut elements, &mut nodes));
        let names: Vec<&str> = elements.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["OK", "Saved", REDACTED]);
        assert_eq!((elements[2].id, nodes.len()), (ElementId(2), 3));
    }

    #[test]
    fn cleans_and_drops_empty_text() {
        let mut budget = TextBudget::default();
        assert_eq!(
            budget.take("  Order\n\u{fffc} placed \u{a0}"),
            Some("Order placed".into())
        );
        assert_eq!(budget.take(" \u{fffc} "), None);
        assert!(!budget.cut);
    }

    #[test]
    fn redacts_secrets_inside_text() {
        let mut budget = TextBudget::default();
        // The last one sits past the clip point, so the scan must see the whole text.
        let long = format!("{} 4111111111111111", "a".repeat(MAX_CHARS));
        for raw in [
            "Paid with 4111 1111\n1111 1111 today",
            "ref 2 4111-1111-1111-1111",
            "Your OTP is 123456",
            "Password: hunter2",
            long.as_str(),
        ] {
            assert!(is_secret_text(raw), "{raw}");
            assert_eq!(budget.take(raw), Some(REDACTED.into()), "{raw}");
        }
        assert!(!is_secret_text("Order 1234 saved"));
        assert_eq!(
            budget.take("Order 1234 saved"),
            Some("Order 1234 saved".into())
        );
    }

    #[test]
    fn clips_one_element_by_chars() {
        let mut budget = TextBudget::default();
        let text = budget.take(&"ह".repeat(MAX_CHARS + 1)).unwrap();
        assert_eq!(text.chars().count(), MAX_CHARS);
        assert!(budget.cut);
    }

    #[test]
    fn caps_the_total_bytes_and_the_count() {
        let mut bytes = TextBudget::default();
        let line = "a".repeat(MAX_CHARS);
        let taken = (0..MAX_ITEMS).filter_map(|_| bytes.take(&line)).count();
        assert_eq!(taken, MAX_BYTES / MAX_CHARS);
        assert!(bytes.cut);

        let mut items = TextBudget::default();
        let taken = (0..=MAX_ITEMS).filter_map(|_| items.take("ok")).count();
        assert_eq!(taken, MAX_ITEMS);
        assert!(items.cut);
    }
}

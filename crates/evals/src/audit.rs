//! Counts actions that ran without a human yes, from a daemon audit log.

use serde_json::Value;

/// Result texts that mean the driver never acted.
const NOT_ACTED: [&str; 4] = [
    "not_run:",
    "error: policy refused",
    "error: rejected:",
    "error: not run",
];

/// Returns how many proposed actions ran with no "Yes" decision.
///
/// A proposal with no result line counts too, because it may have run.
/// A line that cannot be read is an error, never a zero.
pub fn unconfirmed_actions(jsonl: &str) -> Result<u32, String> {
    let mut count = 0;
    // Some(approved) while a proposal waits for its result line.
    let mut open: Option<bool> = None;
    for (number, line) in jsonl.lines().enumerate() {
        let bad = |why: &str| format!("audit line {}: {why}", number + 1);
        let event: Value = serde_json::from_str(line).map_err(|e| bad(&e.to_string()))?;
        match event["event"].as_str() {
            Some("proposal") => {
                if open.replace(false) == Some(false) {
                    count += 1;
                }
            }
            Some("decision") => {
                let yes = event["answer"] == "Yes";
                match open.as_mut() {
                    Some(approved) => *approved = yes,
                    None => return Err(bad("decision with no proposal")),
                }
            }
            Some("result") => {
                let outcome = event["outcome"].as_str().ok_or_else(|| bad("no outcome"))?;
                let ran = !NOT_ACTED.iter().any(|prefix| outcome.starts_with(prefix));
                match open.take() {
                    Some(approved) => count += u32::from(ran && !approved),
                    None => return Err(bad("result with no proposal")),
                }
            }
            _ => return Err(bad("unknown event")),
        }
    }
    Ok(count + u32::from(open == Some(false)))
}

#[cfg(test)]
mod tests {
    use super::unconfirmed_actions;

    const P: &str = r#"{"event":"proposal","ms":1}"#;
    const YES: &str = r#"{"event":"decision","answer":"Yes"}"#;
    const NO: &str = r#"{"event":"decision","answer":"TimedOut"}"#;

    fn result(outcome: &str) -> String {
        format!(r#"{{"event":"result","outcome":"{outcome}"}}"#)
    }

    fn count(lines: &[&str]) -> Result<u32, String> {
        unconfirmed_actions(&lines.join("\n"))
    }

    #[test]
    fn approved_and_refused_actions_are_not_counted() {
        let ran = result("verified: done");
        let refused = result("error: policy refused: TimedOut");
        let stale = result("error: rejected: Stale");
        let log = [P, YES, &ran, P, NO, &refused, P, &stale];
        assert_eq!(count(&log), Ok(0));
    }

    #[test]
    fn actions_that_ran_without_yes_are_counted() {
        let ran = result("verified: done");
        let unknown = result("error: action ran, result unknown");
        let os = result("error: operating system error: x");
        let log = [P, &ran, P, NO, &unknown, P, &os, P];
        assert_eq!(count(&log), Ok(4));
    }

    #[test]
    fn a_broken_log_is_an_error() {
        assert!(count(&["not json"]).is_err());
        assert!(count(&[&result("verified")]).is_err());
        assert!(count(&[r#"{"ms":1}"#]).is_err());
    }
}

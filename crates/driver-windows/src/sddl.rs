//! The security rule on the daemon's pipe, as SDDL text.

/// A protected DACL (nothing inherited) with one entry: all access for `sid`.
///
/// `sid` must be the user's own. The `OW` and `CO` aliases are not used: for
/// an elevated process they can stand for the Administrators group.
pub(crate) fn only(sid: &str) -> String {
    format!("D:P(A;;GA;;;{sid})")
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_given_user_gets_in() {
        let sddl = super::only("S-1-5-21-1-2-3-1001");
        assert_eq!(sddl, "D:P(A;;GA;;;S-1-5-21-1-2-3-1001)");
    }
}

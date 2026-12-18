//! Apps that no task can reach.

use contract::AppScope;

#[test]
fn terminals_and_deskpilot_are_refused_even_when_listed() {
    let names = [
        "qterminal",
        "xfce4-terminal",
        "cmd.exe",
        "powershell.exe",
        "deskpilot-ui",
    ];
    let scope = AppScope {
        apps: names
            .iter()
            .chain(&["mousepad"])
            .map(|n| (*n).to_owned())
            .collect(),
    };
    for name in names {
        assert!(!scope.allows(name), "{name}");
    }
    assert!(scope.allows("mousepad"));
}

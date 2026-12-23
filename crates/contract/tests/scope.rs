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

#[test]
fn settings_passwords_banking_and_security_tools_are_refused_even_when_listed() {
    let names = [
        // System settings.
        "gnome-control-center",
        "systemsettings",
        "SystemSettings.EXE",
        "xfce4-settings-manager",
        "xfce4-power-manager-settings",
        "mmc.exe",
        "regedit.exe",
        // Password managers.
        "keepassxc",
        "KeePassXC.exe",
        "keepassxc-proxy",
        "bitwarden",
        "1Password.exe",
        "lastpass",
        "protonpass",
        "seahorse",
        "kwalletmanager6",
        // Banking apps.
        "banking",
        "my-bank",
        "quicken",
        "starmoney",
        // Security tools.
        "wireshark",
        "nmap",
        "zenmap",
        "burpsuite",
        "gufw",
        "SecHealthUI.exe",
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

#[test]
fn ordinary_apps_are_not_caught_by_the_deny_list() {
    let names = [
        "mousepad",
        "thunar",
        "firefox",
        "notepad",
        "notepad.exe",
        "explorer",
        "msedge",
        "code",
        "compass",
    ];
    let scope = AppScope {
        apps: names.iter().map(|n| (*n).to_owned()).collect(),
    };
    for name in names {
        assert!(scope.allows(name), "{name}");
    }
}

//! Apps refused even when a task lists them.

/// System settings apps and admin tools, Linux and Windows process names.
const SETTINGS: &[&str] = &[
    "cinnamon-settings",
    "compmgmt",
    "control",
    "dconf-editor",
    "devmgmt",
    "diskmgmt",
    "eventvwr",
    "gconf-editor",
    "gnome-control-center",
    "gnome-tweaks",
    "gpedit",
    "kcmshell5",
    "kcmshell6",
    "lusrmgr",
    "lxqt-config",
    "mate-control-center",
    "mmc",
    "ms-settings",
    "msconfig",
    "plasma-systemsettings",
    "regedit",
    "secpol",
    "services",
    "taskmgr",
    "windows-settings",
];

/// Password managers, also matched by name patterns below.
const PASSWORDS: &[&str] = &[
    "bitwarden",
    "dashlane",
    "enpass",
    "keeper",
    "keeperpasswordmanager",
    "lastpass",
    "nordpass",
    "passwordsafe",
    "proton-pass",
    "protonpass",
    "roboform",
    "seahorse",
];

/// Banking apps other than names containing "bank".
const BANKING: &[&str] = &["finanzmanager", "quicken", "starmoney"];

/// Security tools, sniffers, firewalls and security settings.
const SECURITY: &[&str] = &[
    "aircrack-ng",
    "armitage",
    "autoruns",
    "bettercap",
    "bloodhound",
    "burp",
    "burpsuite",
    "cutter",
    "ettercap",
    "fiddler",
    "fiddlerclassic",
    "firewall-config",
    "ghidra",
    "gpa",
    "gufw",
    "hashcat",
    "hydra",
    "john",
    "kismet",
    "kleopatra",
    "lynis",
    "metasploit",
    "mimikatz",
    "mpcmdrun",
    "msascuil",
    "msfconsole",
    "msfvenom",
    "nessus",
    "nmap",
    "openvas",
    "opensnitch",
    "procmon",
    "procexp",
    "radare2",
    "rizin",
    "sechealthui",
    "securityhealthhost",
    "securityhealthsystray",
    "sqlmap",
    "tcpdump",
    "tcpview",
    "tshark",
    "windowsdefender",
    "wireshark",
    "zaproxy",
    "zenmap",
];

/// Lowercase `app` with a trailing `.exe` removed.
fn plain(app: &str) -> String {
    let lower = app.to_ascii_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_owned()
}

/// True when `app` is system settings, a password manager, a banking app or a
/// security tool. Matching is by process name, so an unlisted or renamed app
/// still needs the per-task allowlist.
pub(crate) fn denied(app: &str) -> bool {
    let name = plain(app);
    let name = name.as_str();
    SETTINGS.contains(&name)
        || PASSWORDS.contains(&name)
        || BANKING.contains(&name)
        || SECURITY.contains(&name)
        || name.contains("password")
        || name.contains("keyring")
        || name.contains("bank")
        || name.starts_with("keepass")
        || name.starts_with("1password")
        || name.starts_with("kwallet")
        || name.starts_with("systemsettings")
        || (name.starts_with("xfce4-")
            && (name.ends_with("-settings") || name.contains("-settings-")))
}

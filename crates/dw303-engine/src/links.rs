//! Web addresses offered by the panel's INFO window. Pages cannot navigate, so they
//! name one of these and the host opens it in the browser. Main thread only.
use std::process::{Command, Stdio};

/// Key and address; the page shows the same list.
pub const LINKS: [(&str, &str); 10] = [
    ("source", "https://github.com/alessandrostone/STONAE-303"),
    ("original", "https://github.com/mo0kid/DW-303"),
    ("djw", "https://djwaudio.co/#dw-303"),
    ("ravet", "https://github.com/mo0kid/ravet"),
    ("gpl", "https://www.gnu.org/licenses/gpl-3.0.html"),
    ("vst3", "https://github.com/steinbergmedia/vst3sdk"),
    ("au", "https://github.com/apple/AudioUnitSDK"),
    ("roboto", "https://github.com/googlefonts/roboto-classic"),
    ("font", "https://github.com/jpt/barlow"),
    (
        "notices",
        "https://github.com/alessandrostone/STONAE-303/blob/dev/THIRD-PARTY.txt",
    ),
];

/// Address for a key from the page.
pub fn address(key: &str) -> Result<&'static str, &'static str> {
    LINKS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, address)| *address)
        .ok_or("Unknown link")
}

/// Open one of [`LINKS`] in the default browser without waiting for it. A sandboxed
/// host may refuse; the page shows the addresses as text for that case.
pub fn open(key: &str) -> Result<(), &'static str> {
    let address = address(key)?;
    let quiet = |command: &mut Command| {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
    };
    let started = if cfg!(windows) {
        quiet(Command::new("rundll32").args(["url.dll,FileProtocolHandler", address])).map(drop)
    } else {
        let opener = if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else {
            "xdg-open"
        };
        // The shell leaves the opener in the background and ends at once, so waiting
        // for it neither blocks the panel nor leaves a finished process behind.
        quiet(Command::new("/bin/sh").args(["-c", "\"$0\" \"$1\" &", opener, address]))
            .and_then(|mut shell| shell.wait().map(drop))
    };
    started.map_err(|_| "Could not open the browser")
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_listed_links_open() {
        for (key, address) in super::LINKS {
            assert_eq!(super::address(key), Ok(address));
            assert!(address.starts_with("https://"));
        }
        for key in ["", "https://example.com", "source "] {
            assert!(super::open(key).is_err());
        }
    }
}

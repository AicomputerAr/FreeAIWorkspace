//! Detect running clients that would overwrite a freshly restored login.
//! Nothing is ever killed here; the user closes the tool themselves.

use std::process::Command;

use serde::Serialize;

use super::{Os, Provider};

#[derive(Debug, Clone, Default, Serialize)]
pub struct Running {
    pub cli: bool,
    pub ide: bool,
}

pub fn detect(provider: Provider, os: Os) -> Running {
    let output = match os {
        Os::Windows => {
            let mut command = Command::new("tasklist");
            command.args(["/FO", "CSV", "/NH"]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
            }
            command.output()
        }
        _ => Command::new("ps").args(["-axo", "comm="]).output(),
    };
    match output {
        Ok(out) => classify(provider, os, &String::from_utf8_lossy(&out.stdout)),
        Err(_) => Running::default(),
    }
}

fn classify(provider: Provider, os: Os, listing: &str) -> Running {
    let mut running = Running::default();
    for line in listing.lines() {
        let name = match os {
            Os::Windows => line.split("\",\"").next().unwrap_or("").trim_matches('"'),
            _ => line.trim().rsplit('/').next().unwrap_or(""),
        };
        let name = name.strip_suffix(".exe").unwrap_or(name);
        match provider {
            Provider::Claude => running.cli |= name == "claude",
            Provider::Antigravity => {
                running.cli |= name == "agy";
                running.ide |= name.eq_ignore_ascii_case("antigravity")
                    || name.eq_ignore_ascii_case("antigravity ide");
            }
            Provider::Codex => {}
        }
    }
    running
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_process_listings() {
        let windows = "\"claude.exe\",\"1\",\"Console\"\n\"Antigravity.exe\",\"2\"";
        assert!(classify(Provider::Claude, Os::Windows, windows).cli);
        assert!(classify(Provider::Antigravity, Os::Windows, windows).ide);
        let unix = "/usr/local/bin/agy\nbash";
        let found = classify(Provider::Antigravity, Os::Linux, unix);
        assert!(found.cli && !found.ide);
        assert!(!classify(Provider::Claude, Os::Linux, unix).cli);
    }
}

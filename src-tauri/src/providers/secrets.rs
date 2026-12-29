//! Minimal access to the operating system credential store.
//!
//! The stored bytes are treated as opaque text so each tool gets back exactly
//! what it wrote. The same service/account naming as the owning tool is used.

use anyhow::{bail, Context, Result};

use super::Os;

pub trait SecretStore {
    fn get(&self, service: &str, account: &str) -> Result<Option<String>>;
    fn set(&self, service: &str, account: &str, value: &str) -> Result<()>;
    fn delete(&self, service: &str, account: &str) -> Result<()>;
}

pub struct SystemStore(pub Os);

impl SecretStore for SystemStore {
    fn get(&self, service: &str, account: &str) -> Result<Option<String>> {
        match self.0 {
            Os::MacOs => mac::get(service, account),
            Os::Linux => linux::get(service, account),
            Os::Windows => win::get(service, account),
        }
    }
    fn set(&self, service: &str, account: &str, value: &str) -> Result<()> {
        match self.0 {
            Os::MacOs => mac::set(service, account, value),
            Os::Linux => linux::set(service, account, value),
            Os::Windows => win::set(service, account, value),
        }
    }
    fn delete(&self, service: &str, account: &str) -> Result<()> {
        match self.0 {
            Os::MacOs => mac::delete(service, account),
            Os::Linux => linux::delete(service, account),
            Os::Windows => win::delete(service, account),
        }
    }
}

mod mac {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};

    const NOT_FOUND: i32 = 44;

    pub fn get(service: &str, account: &str) -> Result<Option<String>> {
        let out = Command::new("/usr/bin/security")
            .args(["find-generic-password", "-s", service, "-a", account, "-w"])
            .output()
            .context("Could not run the macOS `security` tool")?;
        if out.status.code() == Some(NOT_FOUND) {
            return Ok(None);
        }
        if !out.status.success() {
            bail!("Keychain read failed. Unlock your login keychain and try again.");
        }
        let text = String::from_utf8(out.stdout).context("Keychain item is not text")?;
        Ok(Some(text.trim_end_matches('\n').to_string()))
    }

    pub fn set(service: &str, account: &str, value: &str) -> Result<()> {
        let hex: String = value.bytes().map(|b| format!("{b:02x}")).collect();
        let quote = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
        let line = format!(
            "add-generic-password -U -s {} -a {} -X {hex}\n",
            quote(service),
            quote(account)
        );
        // `security -i` keeps the secret out of the process list, but its input
        // line is limited, so very large items go through arguments instead.
        let status = if line.len() < 4000 {
            let mut child = Command::new("/usr/bin/security")
                .arg("-i")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?;
            child
                .stdin
                .take()
                .context("No stdin")?
                .write_all(line.as_bytes())?;
            child.wait()?
        } else {
            Command::new("/usr/bin/security")
                .args(["add-generic-password", "-U", "-s", service, "-a", account, "-X", &hex])
                .status()?
        };
        if !status.success() || get(service, account)?.as_deref() != Some(value) {
            bail!("Keychain write failed");
        }
        Ok(())
    }

    pub fn delete(service: &str, account: &str) -> Result<()> {
        let status = Command::new("/usr/bin/security")
            .args(["delete-generic-password", "-s", service, "-a", account])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        if !status.success() && status.code() != Some(NOT_FOUND) {
            bail!("Keychain delete failed");
        }
        Ok(())
    }
}

mod linux {
    use super::*;
    use std::io::{ErrorKind, Write};
    use std::process::{Command, Stdio};

    // Secret Service via libsecret's `secret-tool`. Without it (headless or
    // minimal systems) the tools themselves fall back to token files.
    pub fn get(service: &str, account: &str) -> Result<Option<String>> {
        let out = match Command::new("secret-tool")
            .args(["lookup", "service", service, "username", account])
            .output()
        {
            Ok(out) => out,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        if out.status.success() {
            return Ok(Some(String::from_utf8(out.stdout)?));
        }
        if out.stderr.is_empty() {
            return Ok(None);
        }
        bail!(
            "Keyring read failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )
    }

    pub fn set(service: &str, account: &str, value: &str) -> Result<()> {
        let mut child = Command::new("secret-tool")
            .args(["store", "--label", service, "service", service, "username", account])
            .stdin(Stdio::piped())
            .spawn()
            .context("Install `libsecret-tools` to restore keyring logins")?;
        child
            .stdin
            .take()
            .context("No stdin")?
            .write_all(value.as_bytes())?;
        if !child.wait()?.success() {
            bail!("Keyring write failed");
        }
        Ok(())
    }

    pub fn delete(service: &str, account: &str) -> Result<()> {
        match Command::new("secret-tool")
            .args(["clear", "service", service, "username", account])
            .status()
        {
            Ok(_) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_NOT_FOUND};
    use windows_sys::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    fn target(service: &str, account: &str) -> Vec<u16> {
        wide(&format!("{service}:{account}"))
    }

    pub fn get(service: &str, account: &str) -> Result<Option<String>> {
        let name = target(service, account);
        let mut raw: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `name` is NUL terminated; `raw` is freed with CredFree below.
        unsafe {
            if CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut raw) == 0 {
                let code = GetLastError();
                if code == ERROR_NOT_FOUND {
                    return Ok(None);
                }
                bail!("Credential Manager read failed ({code})");
            }
            let cred = &*raw;
            let bytes = if cred.CredentialBlobSize == 0 {
                Vec::new()
            } else {
                std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize)
                    .to_vec()
            };
            CredFree(raw as *const _);
            Ok(Some(
                String::from_utf8(bytes).context("Credential is not text")?,
            ))
        }
    }

    pub fn set(service: &str, account: &str, value: &str) -> Result<()> {
        let mut name = target(service, account);
        let mut user = wide(account);
        let mut blob = value.as_bytes().to_vec();
        // SAFETY: every pointer stays alive for the duration of the call.
        unsafe {
            let mut cred: CREDENTIALW = std::mem::zeroed();
            cred.Type = CRED_TYPE_GENERIC;
            cred.TargetName = name.as_mut_ptr();
            cred.UserName = user.as_mut_ptr();
            cred.CredentialBlob = blob.as_mut_ptr();
            cred.CredentialBlobSize = blob.len() as u32;
            cred.Persist = CRED_PERSIST_LOCAL_MACHINE;
            if CredWriteW(&cred, 0) == 0 {
                bail!("Credential Manager write failed ({})", GetLastError());
            }
        }
        Ok(())
    }

    pub fn delete(service: &str, account: &str) -> Result<()> {
        let name = target(service, account);
        // SAFETY: `name` is NUL terminated.
        unsafe {
            if CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) == 0
                && GetLastError() != ERROR_NOT_FOUND
            {
                bail!("Credential Manager delete failed");
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod win {
    use super::*;
    pub fn get(_: &str, _: &str) -> Result<Option<String>> {
        Ok(None)
    }
    pub fn set(_: &str, _: &str, _: &str) -> Result<()> {
        bail!("Windows Credential Manager is not available")
    }
    pub fn delete(_: &str, _: &str) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use std::{cell::RefCell, collections::HashMap};

    #[derive(Default)]
    pub struct MemoryStore(pub RefCell<HashMap<(String, String), String>>);

    impl SecretStore for MemoryStore {
        fn get(&self, s: &str, a: &str) -> Result<Option<String>> {
            Ok(self.0.borrow().get(&(s.into(), a.into())).cloned())
        }
        fn set(&self, s: &str, a: &str, v: &str) -> Result<()> {
            self.0.borrow_mut().insert((s.into(), a.into()), v.into());
            Ok(())
        }
        fn delete(&self, s: &str, a: &str) -> Result<()> {
            self.0.borrow_mut().remove(&(s.into(), a.into()));
            Ok(())
        }
    }
}

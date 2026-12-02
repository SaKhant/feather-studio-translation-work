//! OS-backed secret storage for API keys and other account-scoped credentials.

fn validate_account_id(account_id: &str) -> Result<&str, String> {
    let account_id = account_id.trim();
    if account_id.is_empty()
        || account_id.len() > 160
        || account_id
            .chars()
            .any(|c| c.is_control() || c == '/' || c == '\\' || c == ':')
    {
        return Err("Account id is invalid for secure storage".to_string());
    }
    Ok(account_id)
}

#[cfg(windows)]
fn target_name(account_id: &str) -> Result<Vec<u16>, String> {
    let account_id = validate_account_id(account_id)?;
    Ok(format!("Feather Studio/{}/gemini-api-key", account_id)
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect())
}

#[cfg(windows)]
pub fn save(account_id: &str, secret: &str) -> Result<(), String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredWriteW,
    };

    let target = target_name(account_id)?;
    let username: Vec<u16> = "Feather Studio"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut blob = secret.as_bytes().to_vec();
    let credential = CREDENTIALW {
        Flags: 0,
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_ptr() as *mut u16,
        Comment: null_mut(),
        LastWritten: unsafe { std::mem::zeroed() },
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: null_mut(),
        TargetAlias: null_mut(),
        UserName: username.as_ptr() as *mut u16,
    };
    let result = unsafe { CredWriteW(&credential, 0) };
    if result == 0 {
        Err(format!(
            "Windows Credential Manager write failed: {}",
            std::io::Error::last_os_error()
        ))
    } else {
        Ok(())
    }
}

#[cfg(windows)]
pub fn load(account_id: &str) -> Result<Option<String>, String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Security::Credentials::{
        CRED_TYPE_GENERIC, CREDENTIALW, CredFree, CredReadW,
    };

    let target = target_name(account_id)?;
    let mut credential: *mut CREDENTIALW = null_mut();
    let result = unsafe {
        CredReadW(
            target.as_ptr() as *mut u16,
            CRED_TYPE_GENERIC,
            0,
            &mut credential,
        )
    };
    if result == 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(1168) {
            return Ok(None);
        }
        return Err(format!("Windows Credential Manager read failed: {}", error));
    }
    if credential.is_null() {
        return Ok(None);
    }
    let value = unsafe {
        let record = &*credential;
        let bytes =
            std::slice::from_raw_parts(record.CredentialBlob, record.CredentialBlobSize as usize);
        String::from_utf8(bytes.to_vec())
            .map_err(|error| format!("Stored secret is not valid UTF-8: {}", error))
    };
    unsafe {
        CredFree(credential as *mut core::ffi::c_void);
    }
    value.map(Some)
}

#[cfg(windows)]
pub fn remove(account_id: &str) -> Result<(), String> {
    use windows_sys::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredDeleteW};

    let target = target_name(account_id)?;
    let result = unsafe { CredDeleteW(target.as_ptr() as *mut u16, CRED_TYPE_GENERIC, 0) };
    if result == 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(1168) {
            return Ok(());
        }
        Err(format!(
            "Windows Credential Manager delete failed: {}",
            error
        ))
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
pub fn save(account_id: &str, secret: &str) -> Result<(), String> {
    let account_id = validate_account_id(account_id)?;
    #[cfg(target_os = "macos")]
    {
        let status = std::process::Command::new("security")
            .args([
                "add-generic-password",
                "-a",
                account_id,
                "-s",
                &format!("Feather Studio/{}/gemini-api-key", account_id),
                "-w",
                secret,
                "-U",
            ])
            .status()
            .map_err(|error| format!("macOS Keychain is unavailable: {}", error))?;
        return status
            .success()
            .then_some(())
            .ok_or_else(|| "macOS Keychain rejected the secret".to_string());
    }
    #[cfg(target_os = "linux")]
    {
        use std::io::Write;
        let mut child = std::process::Command::new("secret-tool")
            .args([
                "store",
                "--label",
                "Feather Studio Gemini API key",
                "service",
                "feather-studio",
                "account",
                account_id,
            ])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|error| format!("Linux Secret Service is unavailable: {}", error))?;
        child
            .stdin
            .take()
            .ok_or_else(|| "Could not open Secret Service input".to_string())?
            .write_all(secret.as_bytes())
            .map_err(|error| error.to_string())?;
        let status = child.wait().map_err(|error| error.to_string())?;
        return status
            .success()
            .then_some(())
            .ok_or_else(|| "Linux Secret Service rejected the secret".to_string());
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (account_id, secret);
        Err("No supported OS secret-store integration is available".to_string())
    }
}

#[cfg(not(windows))]
pub fn load(account_id: &str) -> Result<Option<String>, String> {
    let account_id = validate_account_id(account_id)?;
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("security")
            .args([
                "find-generic-password",
                "-a",
                account_id,
                "-s",
                &format!("Feather Studio/{}/gemini-api-key", account_id),
                "-w",
            ])
            .output()
            .map_err(|error| format!("macOS Keychain is unavailable: {}", error))?;
        if !output.status.success() {
            return Ok(None);
        }
        return String::from_utf8(output.stdout)
            .map(|value| Some(value.trim_end().to_string()))
            .map_err(|error| error.to_string());
    }
    #[cfg(target_os = "linux")]
    {
        let output = std::process::Command::new("secret-tool")
            .args(["lookup", "service", "feather-studio", "account", account_id])
            .output()
            .map_err(|error| format!("Linux Secret Service is unavailable: {}", error))?;
        if !output.status.success() {
            return Ok(None);
        }
        return String::from_utf8(output.stdout)
            .map(|value| Some(value.trim_end().to_string()))
            .map_err(|error| error.to_string());
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = account_id;
        Err("No supported OS secret-store integration is available".to_string())
    }
}

#[cfg(not(windows))]
pub fn remove(account_id: &str) -> Result<(), String> {
    let account_id = validate_account_id(account_id)?;
    #[cfg(target_os = "macos")]
    {
        let status = std::process::Command::new("security")
            .args([
                "delete-generic-password",
                "-a",
                account_id,
                "-s",
                &format!("Feather Studio/{}/gemini-api-key", account_id),
            ])
            .status()
            .map_err(|error| format!("macOS Keychain is unavailable: {}", error))?;
        return status
            .success()
            .then_some(())
            .ok_or_else(|| "macOS Keychain could not remove the secret".to_string());
    }
    #[cfg(target_os = "linux")]
    {
        let status = std::process::Command::new("secret-tool")
            .args(["clear", "service", "feather-studio", "account", account_id])
            .status()
            .map_err(|error| format!("Linux Secret Service is unavailable: {}", error))?;
        return status
            .success()
            .then_some(())
            .ok_or_else(|| "Linux Secret Service could not remove the secret".to_string());
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = account_id;
        Err("No supported OS secret-store integration is available".to_string())
    }
}

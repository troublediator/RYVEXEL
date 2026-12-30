use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SignatureState {
    Unavailable,
    Unsigned,
    Valid,
    Invalid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignatureReport {
    pub state: SignatureState,
    pub publisher: Option<String>,
    pub reason: String,
}

pub fn verify_authenticode(path: &Path) -> SignatureReport {
    #[cfg(windows)]
    {
        windows_verify(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        SignatureReport {
            state: SignatureState::Unavailable,
            publisher: None,
            reason: "Authenticode verification uses WinVerifyTrust with WINTRUST_ACTION_GENERIC_VERIFY_V2 and is unavailable on this non-Windows host.".into(),
        }
    }
}

#[cfg(windows)]
fn windows_verify(path: &Path) -> SignatureReport {
    use std::os::windows::ffi::OsStrExt;

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HANDLE, HWND};
    use windows::Win32::Security::WinTrust::{
        WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_FILE_INFO,
        WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY,
        WTD_UI_NONE,
    };

    // WinVerifyTrust cannot open paths beyond MAX_PATH without the verbatim prefix.
    let resolved = if path.as_os_str().encode_wide().count() >= 248 {
        std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    } else {
        path.to_path_buf()
    };
    let wide: Vec<u16> = resolved
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut file_info = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(wide.as_ptr()),
        hFile: HANDLE::default(),
        pgKnownSubject: std::ptr::null_mut(),
    };
    let mut data = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        dwStateAction: WTD_STATEACTION_VERIFY,
        ..Default::default()
    };
    data.Anonymous.pFile = &mut file_info;

    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let status =
        unsafe { WinVerifyTrust(HWND::default(), &mut action, &mut data as *mut _ as *mut _) };

    data.dwStateAction = WTD_STATEACTION_CLOSE;
    let _ = unsafe { WinVerifyTrust(HWND::default(), &mut action, &mut data as *mut _ as *mut _) };

    classify_status(status)
}

#[cfg(any(windows, test))]
fn classify_status(status: i32) -> SignatureReport {
    match status {
        0 => SignatureReport {
            state: SignatureState::Valid,
            publisher: None,
            reason: "WinVerifyTrust reported a trusted signature. Publisher extraction is not implemented in this slice.".into(),
        },
        status
            if status == (0x800B0100u32 as i32)
                || status == (0x800B0003u32 as i32)
                || status == (0x800B0001u32 as i32) =>
        {
            SignatureReport {
                state: SignatureState::Unsigned,
                publisher: None,
                reason: "WinVerifyTrust reported that the file is not signed, or that the file form has no Authenticode subject. Absence of a signature is not a detection.".into(),
            }
        }
        // CRYPT_E_FILE_ERROR and Win32 I/O failures say nothing about a signature.
        status if status as u32 == 0x8009_2003 || status as u32 & 0xFFFF_0000 == 0x8007_0000 => {
            SignatureReport {
                state: SignatureState::Unavailable,
                publisher: None,
                reason: format!("WinVerifyTrust could not read the file (status {status:#x})."),
            }
        }
        other => SignatureReport {
            state: SignatureState::Invalid,
            publisher: None,
            reason: format!("WinVerifyTrust returned status {other:#x}."),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_failures_are_not_invalid_signatures() {
        assert_eq!(classify_status(0x8009_2003_u32 as i32).state, SignatureState::Unavailable);
        assert_eq!(classify_status(0x8007_0020_u32 as i32).state, SignatureState::Unavailable);
        assert_eq!(classify_status(0x8009_6010_u32 as i32).state, SignatureState::Invalid);
        assert_eq!(classify_status(0x800B_0100_u32 as i32).state, SignatureState::Unsigned);
    }
}

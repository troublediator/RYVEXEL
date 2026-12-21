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

    let wide: Vec<u16> = path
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
        other => SignatureReport {
            state: SignatureState::Invalid,
            publisher: None,
            reason: format!("WinVerifyTrust returned status {other:#x}."),
        },
    }
}

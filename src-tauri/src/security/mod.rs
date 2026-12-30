//! Resolution of Windows system tools.

#[cfg(windows)]
pub fn system_tool(program: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let root = std::env::var_os("SystemRoot")
        .or_else(|| std::env::var_os("WINDIR"))
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
    // An absolute path keeps a same-named binary beside the app from running.
    let mut command = std::process::Command::new(root.join("System32").join(program));
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// Console tools write redirected output in the OEM code page.
#[cfg(windows)]
pub fn decode_console_output(bytes: &[u8]) -> String {
    decode_code_page(bytes, unsafe { windows::Win32::Globalization::GetOEMCP() })
}

#[cfg(windows)]
fn decode_code_page(bytes: &[u8], code_page: u32) -> String {
    use windows::Win32::Globalization::{MultiByteToWideChar, MULTI_BYTE_TO_WIDE_CHAR_FLAGS};
    const CP_UTF8: u32 = 65001;
    if bytes.is_ascii() || code_page == CP_UTF8 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    let flags = MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0);
    let needed = unsafe { MultiByteToWideChar(code_page, flags, bytes, None) };
    if needed <= 0 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    let mut wide = vec![0_u16; needed as usize];
    let written = unsafe { MultiByteToWideChar(code_page, flags, bytes, Some(&mut wide)) };
    String::from_utf16_lossy(&wide[..written.max(0) as usize])
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn oem_console_output_is_decoded() {
        assert_eq!(super::decode_code_page(&[0x91, 0xAB, 0xE3], 866), "Слу");
        assert_eq!(super::decode_code_page("Слу".as_bytes(), 65001), "Слу");
        assert_eq!(super::decode_code_page(b"", 866), "");
    }
}

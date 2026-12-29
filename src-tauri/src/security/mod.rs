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

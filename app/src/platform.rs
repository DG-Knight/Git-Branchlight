//! เปิดเครื่องมือ Windows โดยส่งพาธเป็นอาร์กิวเมนต์ ไม่ประกอบคำสั่ง shell จากพาธคลัง
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[cfg(windows)]
pub fn choose_folder() -> Result<Option<PathBuf>, String> {
    use std::ffi::c_void;
    #[repr(C)]
    struct BrowseInfo {
        owner: *mut c_void,
        root: *const c_void,
        display: *mut u16,
        title: *const u16,
        flags: u32,
        callback: *const c_void,
        param: isize,
        image: i32,
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHBrowseForFolderW(info: *const BrowseInfo) -> *mut c_void;
        fn SHGetPathFromIDListW(item: *const c_void, path: *mut u16) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
        fn CoUninitialize();
        fn CoTaskMemFree(ptr: *mut c_void);
    }
    let title: Vec<u16> = "Choose a repository folder\0".encode_utf16().collect();
    let mut display = [0u16; 260];
    let mut path = [0u16; 260];
    // บัฟเฟอร์คงอยู่ตลอดการเรียก Windows และคืนหน่วยความจำที่ Shell จัดสรรทุกครั้ง
    unsafe {
        let initialized = CoInitializeEx(std::ptr::null_mut(), 2) >= 0;
        let info = BrowseInfo {
            owner: std::ptr::null_mut(),
            root: std::ptr::null(),
            display: display.as_mut_ptr(),
            title: title.as_ptr(),
            flags: 0x41,
            callback: std::ptr::null(),
            param: 0,
            image: 0,
        };
        let item = SHBrowseForFolderW(&info);
        let result = if item.is_null() {
            Ok(None)
        } else {
            let ok = SHGetPathFromIDListW(item, path.as_mut_ptr());
            CoTaskMemFree(item);
            if ok == 0 {
                Err("Select a local filesystem folder.".into())
            } else {
                let end = path.iter().position(|c| *c == 0).unwrap_or(path.len());
                Ok(Some(PathBuf::from(String::from_utf16_lossy(&path[..end]))))
            }
        };
        if initialized {
            CoUninitialize();
        }
        result
    }
}

#[cfg(not(windows))]
pub fn choose_folder() -> Result<Option<PathBuf>, String> {
    Err("Enter the local folder path.".into())
}

pub fn find_editor() -> String {
    for (base, suffix) in [
        ("LOCALAPPDATA", "Programs/Microsoft VS Code/Code.exe"),
        ("ProgramFiles", "Microsoft VS Code/Code.exe"),
    ] {
        if let Some(base) = std::env::var_os(base) {
            let path = PathBuf::from(base).join(suffix);
            if path.is_file() {
                return path.to_string_lossy().into_owned();
            }
        }
    }
    String::new()
}

pub fn command_for(kind: &str, root: &Path, editor: &str) -> Result<Command, String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let windows =
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()));
    let mut command = match kind {
        "explorer" => {
            let mut c = Command::new(windows.join("explorer.exe"));
            c.arg(&root);
            c
        }
        "cmd" | "powershell" => {
            let mut c = if kind == "powershell" {
                Command::new(windows.join("System32/WindowsPowerShell/v1.0/powershell.exe"))
            } else {
                let mut c = Command::new(windows.join("System32/cmd.exe"));
                c.args(["/D", "/K"]);
                c
            };
            c.current_dir(&root);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                c.creation_flags(0x00000010);
            }
            c
        }
        "editor" => {
            let path = Path::new(editor);
            if !path.is_absolute()
                || !path.is_file()
                || path
                    .extension()
                    .is_none_or(|e| !e.eq_ignore_ascii_case("exe"))
            {
                return Err("Select an existing editor .exe in File > Options…".into());
            }
            let mut c = Command::new(path);
            c.arg(&root);
            c
        }
        _ => return Err("Unknown external tool".into()),
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(command)
}

pub fn open(kind: &str, root: &Path, editor: &str) -> Result<(), String> {
    let mut child = command_for(kind, root, editor)?
        .spawn()
        .map_err(|e| format!("Cannot open {kind}: {e}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn github_url(raw: &str) -> Option<String> {
    let path = raw
        .strip_prefix("https://github.com/")
        .or_else(|| raw.strip_prefix("git@github.com:"))
        .or_else(|| raw.strip_prefix("ssh://git@github.com/"))?
        .trim_end_matches('/')
        .trim_end_matches(".git");
    let parts: Vec<_> = path.split('/').collect();
    if parts.len() != 2
        || parts.iter().any(|p| {
            p.is_empty()
                || *p == "."
                || *p == ".."
                || !p
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        })
    {
        return None;
    }
    Some(format!("https://github.com/{path}"))
}
pub fn remote_url(root: &Path) -> Option<String> {
    let repo = gix::open(root).ok()?;
    let config = repo.config_snapshot();
    let value = config.string("remote.origin.url")?;
    github_url(&value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remote_links_accept_only_github_repository_urls() {
        assert_eq!(
            github_url("git@github.com:owner/repo.git"),
            Some("https://github.com/owner/repo".into())
        );
        assert_eq!(
            github_url("https://github.com/owner/repo.git"),
            Some("https://github.com/owner/repo".into())
        );
        for raw in [
            "https://github.com.evil/a/b",
            "https://github.com/a/b&calc",
            "file:///x",
            "https://github.com/../b",
        ] {
            assert!(github_url(raw).is_none());
        }
    }
    #[test]
    fn cmd_never_interpolates_repository_path_as_a_command() {
        let root = std::env::temp_dir().join(format!("branchlight & shell {}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let cmd = command_for("cmd", &root, "").unwrap();
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), vec!["/D", "/K"]);
        assert_eq!(
            cmd.get_current_dir(),
            Some(root.canonicalize().unwrap().as_path())
        );
        assert!(command_for("editor", &root, "missing.exe").is_err());
        std::fs::remove_dir(root).unwrap();
    }
}

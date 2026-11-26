//! รับข้อมูลด้วย gitoxide โดยไม่เปิด git.exe และไม่เขียนทับโฟลเดอร์โคลนเดิม
use std::{path::Path, sync::atomic::AtomicBool};

pub fn clone_repository(url: &str, path: &Path) -> Result<(), String> {
    if path.exists() {
        return Err("Choose a new folder. Existing folders are never overwritten.".into());
    }
    if !url.starts_with("https://") {
        return Err("Enter an HTTPS repository URL.".into());
    }
    if crate::git_actions::available() {
        return crate::git_actions::clone_https(url, path);
    }
    let interrupt = AtomicBool::new(false);
    let mut prepare = gix::prepare_clone(url, path)
        .map_err(|e| e.to_string())?
        .configure_connection(|connection| {
            connection.set_credentials(|_| Ok(None));
            Ok(())
        });
    let (mut checkout, _) = prepare
        .fetch_then_checkout(gix::progress::Discard, &interrupt)
        .map_err(|e| e.to_string())?;
    checkout
        .main_worktree(gix::progress::Discard, &interrupt)
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn fetch_origin(path: &Path) -> Result<(), String> {
    if crate::git_actions::available() {
        return crate::git_actions::git(path, &["fetch", "origin"]).map(|_| ());
    }
    let repo = gix::open(path).map_err(|e| e.to_string())?;
    let remote = repo.find_remote("origin").map_err(|e| e.to_string())?;
    let url = remote
        .url(gix::remote::Direction::Fetch)
        .ok_or("Origin has no URL")?;
    if !url.to_string().starts_with("https://") {
        return Err("Fetch currently supports HTTPS origins. Your files were not changed.".into());
    }
    let mut connection = remote
        .connect(gix::remote::Direction::Fetch)
        .map_err(|e| e.to_string())?;
    connection.set_credentials(|_| Ok(None));
    let prepare = connection
        .prepare_fetch(gix::progress::Discard, Default::default())
        .map_err(|e| e.to_string())?;
    prepare
        .receive(gix::progress::Discard, &AtomicBool::new(false))
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clone_never_overwrites_an_existing_folder() {
        let root = std::env::current_dir().unwrap();
        assert!(clone_repository("https://example.com/repo", &root)
            .unwrap_err()
            .contains("never overwritten"));
    }
    #[test]
    fn rejects_non_https_before_creating_destination() {
        let path =
            std::env::temp_dir().join(format!("branchlight-invalid-clone-{}", std::process::id()));
        assert!(clone_repository("ssh://example.com/repo", &path).is_err());
        assert!(!path.exists());
    }
}

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

fn executable() -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        for (base, suffix) in [
            ("ProgramFiles", "Git/cmd/git.exe"),
            ("LOCALAPPDATA", "Programs/Git/cmd/git.exe"),
        ] {
            if let Some(dir) = std::env::var_os(base) {
                let p = PathBuf::from(dir).join(suffix);
                if p.is_file() {
                    return Ok(p);
                }
            }
        }
    }
    for dir in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        let p = dir.join(if cfg!(windows) { "git.exe" } else { "git" });
        if p.is_absolute() && p.is_file() {
            return Ok(p);
        }
    }
    Err("Install Git for Windows with Git Credential Manager to use Git actions.".into())
}

pub fn available() -> bool {
    executable().is_ok()
}

fn command() -> Result<Command, String> {
    let mut c = Command::new(executable()?);
    c.stdin(Stdio::null())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .env("GIT_MERGE_AUTOEDIT", "no");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    Ok(c)
}

fn output(mut cmd: Command) -> Result<String, String> {
    let result = cmd.output().map_err(|e| e.to_string())?;
    if result.status.success() {
        return String::from_utf8(result.stdout)
            .map_err(|_| "Git returned a non-UTF-8 filename or message.".into());
    }
    let errors = String::from_utf8_lossy(&result.stderr);
    let details = if errors.trim().is_empty() {
        String::from_utf8_lossy(&result.stdout)
    } else {
        errors
    };
    Err(format!(
        "Git exited with {}. {}",
        result.status,
        details.trim().chars().take(2400).collect::<String>()
    ))
}

pub fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let mut c = command()?;
    c.current_dir(root).args(args);
    output(c)
}
pub fn login() -> Result<(), String> {
    git(
        &std::env::temp_dir(),
        &["credential-manager", "github", "login", "--browser"],
    )
    .map(|_| ())
}
pub fn clone_https(url: &str, path: &Path) -> Result<(), String> {
    if path.exists() {
        return Err("Choose a new folder. Existing folders are never overwritten.".into());
    }
    let host = url
        .strip_prefix("https://")
        .and_then(|s| s.split('/').next())
        .unwrap_or("");
    if host.is_empty() || host.contains('@') || url.chars().any(char::is_control) {
        return Err("Enter an HTTPS repository URL without embedded credentials.".into());
    }
    let mut c = command()?;
    c.current_dir(std::env::temp_dir())
        .args(["clone", "--", url])
        .arg(std::path::absolute(path).map_err(|e| e.to_string())?);
    output(c).map(|_| ())
}
#[derive(Clone, Default)]
pub struct State {
    pub branch: String,
    pub upstream: String,
    pub ahead: Option<(u64, u64)>,
    pub remotes: Vec<String>,
    pub branches: Vec<String>,
    pub stashes: Vec<(String, String)>,
    pub conflicts: Vec<String>,
    pub sequence: Option<&'static str>,
}
impl State {
    pub fn read(root: &Path) -> Result<Self, String> {
        let repo = gix::open(root).map_err(|e| e.to_string())?;
        let dir = repo.git_dir();
        let sequence = if dir.join("rebase-merge").exists() || dir.join("rebase-apply").exists() {
            Some("rebase")
        } else if dir.join("MERGE_HEAD").exists() {
            Some("merge")
        } else {
            None
        };
        let branch = repo
            .head_name()
            .map_err(|e| e.to_string())?
            .map(|n| n.shorten().to_string())
            .unwrap_or_default();
        let refs = git(
            root,
            &[
                "for-each-ref",
                "--format=%(refname)%09%(symref)",
                "refs/heads",
                "refs/remotes",
            ],
        )?;
        let branches = refs
            .lines()
            .filter_map(|s| s.split_once('\t'))
            .filter(|(_, sym)| sym.is_empty())
            .map(|(r, _)| r.to_string())
            .filter(|r| r != &format!("refs/heads/{branch}"))
            .collect();
        let upstream = git(
            root,
            &[
                "for-each-ref",
                "--format=%(upstream:short)",
                &format!("refs/heads/{branch}"),
            ],
        )?
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_owned();
        let ahead = if upstream.is_empty() {
            None
        } else {
            git(
                root,
                &["rev-list", "--left-right", "--count", "HEAD...@{upstream}"],
            )
            .ok()
            .and_then(|line| {
                let (a, b) = line.trim().split_once('\t')?;
                Some((a.parse().ok()?, b.parse().ok()?))
            })
        };
        let remotes = git(root, &["remote"])?.lines().map(str::to_owned).collect();
        let stashes = git(root, &["stash", "list", "--format=%H%x09%gs"])?
            .lines()
            .filter_map(|s| s.split_once('\t'))
            .map(|(sha, label)| (sha.into(), label.into()))
            .collect();
        let conflicts = git(root, &["diff", "--name-only", "--diff-filter=U", "-z"])?
            .split_terminator('\0')
            .map(str::to_owned)
            .collect();
        Ok(Self {
            branch,
            upstream,
            ahead,
            remotes,
            branches,
            stashes,
            conflicts,
            sequence,
        })
    }
}

#[derive(Clone)]
pub enum Action {
    Push,
    Pull,
    Fetch,
    AddOrigin(String),
    Merge(String),
    Squash(String),
    Rebase(String),
    Stash(String),
    Apply(String),
    Resolve(String, Option<&'static str>),
    SaveResolution(String, String, String),
    Continue,
    Abort,
}

pub fn perform(root: &Path, expected_branch: &str, action: Action) -> Result<(), String> {
    let s = State::read(root)?;
    if s.branch != expected_branch {
        return Err("The active branch changed. Review the updated branch and retry.".into());
    }
    match action {
        Action::AddOrigin(url) => {
            let host = url
                .strip_prefix("https://")
                .and_then(|s| s.split('/').next())
                .unwrap_or("");
            if host.is_empty() || host.contains('@') || url.chars().any(char::is_control) {
                return Err("Enter an HTTPS remote URL without embedded credentials.".into());
            }
            git(root, &["remote", "add", "origin", &url])?
        }
        Action::Fetch => git(root, &["fetch", "--all"])?,
        Action::Push if s.branch.is_empty() => {
            return Err("Switch to a local branch before pushing.".into())
        }
        Action::Push if s.upstream.is_empty() => git(
            root,
            &[
                "push",
                "--set-upstream",
                "origin",
                &format!("refs/heads/{0}:refs/heads/{0}", s.branch),
            ],
        )?,
        Action::Push => {
            let remote = git(
                root,
                &["config", "--get", &format!("branch.{}.remote", s.branch)],
            )?;
            let target = git(
                root,
                &["config", "--get", &format!("branch.{}.merge", s.branch)],
            )?;
            git(
                root,
                &[
                    "push",
                    "--",
                    remote.trim(),
                    &format!("refs/heads/{}:{}", s.branch, target.trim()),
                ],
            )?
        }
        Action::Pull => git(root, &["pull", "--ff-only"])?,
        Action::Merge(r) | Action::Squash(r) | Action::Rebase(r) if !s.branches.contains(&r) => {
            return Err("Select an existing branch.".into())
        }
        Action::Merge(r) => git(root, &["merge", "--no-edit", "--", &r])?,
        Action::Squash(r) => git(root, &["merge", "--squash", "--", &r])?,
        Action::Rebase(r) => git(root, &["rebase", "--", &r])?,
        Action::Stash(msg) => git(
            root,
            &[
                "stash",
                "push",
                "--include-untracked",
                "-m",
                if msg.trim().is_empty() {
                    "Branchlight stash"
                } else {
                    &msg
                },
            ],
        )?,
        Action::Apply(sha) => {
            if !s.stashes.iter().any(|(id, _)| id == &sha) {
                return Err("This stash is no longer available.".into());
            }
            git(root, &["stash", "apply", &sha])?
        }
        Action::Resolve(path, side) => {
            if !s.conflicts.contains(&path) {
                return Err("This file no longer has an unresolved conflict.".into());
            }
            if let Some(side) = side {
                let stage = match side {
                    "--ours" => "2",
                    "--theirs" => "3",
                    _ => return Err("Unknown conflict side.".into()),
                };
                let stages = git(
                    root,
                    &[
                        "--literal-pathspecs",
                        "ls-files",
                        "--unmerged",
                        "-z",
                        "--",
                        &path,
                    ],
                )?;
                if !stages
                    .split_terminator('\0')
                    .filter_map(|l| l.split_once('\t'))
                    .any(|(metadata, _)| metadata.split_whitespace().last() == Some(stage))
                {
                    return git(root, &["--literal-pathspecs", "rm", "--", &path]).map(|_| ());
                }
                git(
                    root,
                    &["--literal-pathspecs", "checkout", side, "--", &path],
                )?;
            }
            git(root, &["--literal-pathspecs", "add", "-A", "--", &path])?
        }
        Action::SaveResolution(path, original, edited) => {
            if !s.conflicts.contains(&path) {
                return Err("This file no longer has an unresolved conflict.".into());
            }
            let file = crate::repository::safe_path(root, &path)?;
            let mut lock = gix_lock::File::acquire_to_update_resource(
                &file,
                gix_lock::acquire::Fail::Immediately,
                None,
            )
            .map_err(|e| e.to_string())?;
            if read_conflict(root, &path)? != original {
                return Err(
                    "The file changed on disk. Copy your edits and reopen the file before saving."
                        .into(),
                );
            }
            use std::io::Write;
            lock.write_all(edited.as_bytes())
                .map_err(|e| e.to_string())?;
            std::fs::set_permissions(
                lock.lock_path(),
                std::fs::metadata(&file)
                    .map_err(|e| e.to_string())?
                    .permissions(),
            )
            .map_err(|e| e.to_string())?;
            lock.commit().map_err(|e| e.to_string())?;
            git(root, &["--literal-pathspecs", "add", "--", &path])?
        }
        Action::Continue | Action::Abort => {
            let kind = s.sequence.ok_or("No merge or rebase in progress.")?;
            git(
                root,
                &[
                    kind,
                    if matches!(action, Action::Continue) {
                        "--continue"
                    } else {
                        "--abort"
                    },
                ],
            )?
        }
    };
    Ok(())
}

pub fn read_conflict(root: &Path, path: &str) -> Result<String, String> {
    let file = crate::repository::safe_path(root, path)?;
    let metadata = std::fs::symlink_metadata(&file).map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.len() > 256 * 1024 {
        return Err("Use the external editor or choose a side for this file. The built-in editor supports regular text files up to 256 KiB.".into());
    }
    let text = std::fs::read_to_string(file)
        .map_err(|_| "Use the external editor for this file encoding.".to_string())?;
    if text.contains('\0') {
        return Err("Use a version button to resolve binary files.".into());
    }
    Ok(text)
}

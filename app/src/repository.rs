//! อ่านคลังโดยตรงด้วย Rust ไม่เปิดโปรเซส Git หรือแก้ไขไฟล์ผู้ใช้ขณะดูข้อมูล
use gix::bstr::ByteSlice;
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
};

pub type Result<T> = std::result::Result<T, String>;
pub const PREVIEW_LIMIT: usize = 256 * 1024;
pub const HISTORY_LIMIT: usize = 300;
pub const CHANGE_LIMIT: usize = 10_000;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Clone, Debug)]
pub struct ChangedFile {
    pub path: String,
    pub kind: String,
    pub staged: bool,
}
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub root: PathBuf,
    pub branch: String,
    pub branches: Vec<String>,
    pub changes: Vec<ChangedFile>,
    pub truncated: bool,
}
#[derive(Clone, Debug)]
pub struct Commit {
    pub id: String,
    pub summary: String,
    pub author: String,
}

pub fn initialize(path: &Path) -> Result<()> {
    if path.join(".git").exists() {
        return Err("This folder already contains a repository.".into());
    }
    gix::init(path).map_err(err)?;
    Ok(())
}

/// สร้างคลังในโฟลเดอร์ใหม่เท่านั้น เพื่อไม่เขียนทับไฟล์เดิมจากแบบฟอร์ม
pub fn create_repository(
    parent: &Path,
    name: &str,
    description: &str,
    readme: bool,
    ignore: &str,
    license: &str,
) -> Result<PathBuf> {
    let name = name.trim();
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
    {
        return Err("Enter a valid repository name without path separators.".into());
    }
    let ignore_text = match ignore {
        "None" => "",
        "Rust" => "/target/\n",
        "Node" => "node_modules/\n.env\n",
        "Python" => "__pycache__/\n*.pyc\n.venv/\n",
        _ => return Err("Unsupported Git ignore template.".into()),
    };
    if !["None", "MIT"].contains(&license) {
        return Err("Unsupported license template.".into());
    }
    let root = parent.join(name);
    fs::create_dir(&root).map_err(|e| format!("Cannot create repository folder: {e}"))?;
    // ขอบเขตกู้คืนจำกัดเฉพาะโฟลเดอร์ที่ฟังก์ชันนี้เพิ่งสร้างสำเร็จ
    let result = (|| -> Result<()> {
        initialize(&root)?;
        if readme {
            fs::write(
                root.join("README.md"),
                format!("# {name}\n\n{description}\n"),
            )
            .map_err(err)?;
        }
        if !ignore_text.is_empty() {
            fs::write(root.join(".gitignore"), ignore_text).map_err(err)?;
        }
        if license == "MIT" {
            fs::write(root.join("LICENSE"), include_str!("../templates/MIT.txt")).map_err(err)?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&root);
        return Err(error);
    }
    Ok(root)
}

/// ยกเลิกการเตรียมไฟล์โดยคืนรายการในดัชนีจาก HEAD และไม่เปลี่ยนไฟล์งาน
pub fn unstage_file(root: &Path, relative: &str) -> Result<()> {
    set_files_staged(root, &[relative.to_owned()], false)
}

pub fn inspect(path: &Path) -> Result<Snapshot> {
    let repo = gix::open(path).map_err(err)?;
    let root = repo
        .workdir()
        .ok_or("Bare repositories have no working files.")?
        .to_owned();
    let branch = repo
        .head_name()
        .map_err(err)?
        .map(|n| n.shorten().to_str_lossy().into_owned())
        .unwrap_or_else(|| "Detached HEAD".into());
    let mut branches = Vec::new();
    for reference in repo
        .references()
        .map_err(err)?
        .local_branches()
        .map_err(err)?
    {
        branches.push(
            reference
                .map_err(err)?
                .name()
                .shorten()
                .to_str_lossy()
                .into_owned(),
        );
    }
    branches.sort();
    let mut changes: BTreeMap<String, ChangedFile> = BTreeMap::new();
    let mut truncated = false;
    let status = repo
        .status(gix::progress::Discard)
        .map_err(err)?
        .untracked_files(gix::status::UntrackedFiles::Files)
        .into_iter(std::iter::empty::<gix::bstr::BString>())
        .map_err(err)?;
    for item in status {
        let item = item.map_err(err)?;
        let path = item.location().to_str_lossy().into_owned();
        let (kind, staged) = match &item {
            gix::status::Item::IndexWorktree(change) => match change.summary() {
                Some(summary) => (format!("{summary:?}"), false),
                None => continue,
            },
            gix::status::Item::TreeIndex(_) => ("Staged".to_owned(), true),
        };
        if let Some(existing) = changes.get_mut(&path) {
            existing.staged |= staged;
            if !staged {
                existing.kind = kind;
            }
        } else {
            if changes.len() == CHANGE_LIMIT {
                truncated = true;
                break;
            }
            changes.insert(path.clone(), ChangedFile { path, kind, staged });
        }
    }
    Ok(Snapshot {
        root,
        branch,
        branches,
        changes: changes.into_values().collect(),
        truncated,
    })
}

pub fn history(path: &Path) -> Result<Vec<Commit>> {
    let repo = gix::open(path).map_err(err)?;
    let head = repo.head().map_err(err)?;
    if head.is_unborn() {
        return Ok(Vec::new());
    }
    let id = repo.head_id().map_err(err)?;
    let mut commits = Vec::new();
    for info in id.ancestors().all().map_err(err)?.take(HISTORY_LIMIT) {
        let commit = info.map_err(err)?.object().map_err(err)?;
        commits.push(Commit {
            id: commit.id.to_string(),
            summary: commit
                .message_raw()
                .map_err(err)?
                .to_str_lossy()
                .lines()
                .next()
                .unwrap_or("")
                .to_owned(),
            author: commit
                .author()
                .map_err(err)?
                .name
                .to_str_lossy()
                .into_owned(),
        });
    }
    Ok(commits)
}

pub(crate) fn safe_path(root: &Path, relative: &str) -> Result<PathBuf> {
    let target = safe_entry_path(root, relative)?;
    let root = root.canonicalize().map_err(err)?;
    if target.exists() && !target.canonicalize().map_err(err)?.starts_with(&root) {
        return Err("Links outside the repository are not opened.".into());
    }
    Ok(target)
}

// อ่านชื่อปลายทางของลิงก์ได้ แต่ห้ามตามลิงก์ในโฟลเดอร์แม่ออกนอกคลัง
fn safe_entry_path(root: &Path, relative: &str) -> Result<PathBuf> {
    let relative = Path::new(relative);
    if relative
        .components()
        .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err("The file must be inside this repository.".into());
    }
    if relative
        .components()
        .any(|c| c.as_os_str().eq_ignore_ascii_case(".git"))
    {
        return Err("Git metadata cannot be previewed here.".into());
    }
    let root = root.canonicalize().map_err(err)?;
    let target = root.join(relative);
    let mut parent = target.parent();
    while let Some(directory) = parent {
        if fs::symlink_metadata(directory).is_ok() {
            if !directory.canonicalize().map_err(err)?.starts_with(&root) {
                return Err("Links outside the repository are not opened.".into());
            }
            break;
        }
        parent = directory.parent();
    }
    Ok(target)
}

fn text_preview(data: &[u8], truncated: bool) -> String {
    if data.contains(&0) {
        return "Binary file — text preview is unavailable.".into();
    }
    let mut text = String::from_utf8_lossy(data).into_owned();
    if truncated {
        text.push_str("\n\n[Preview limited to 256 KiB]");
    }
    text
}

pub fn read_file(root: &Path, relative: &str) -> Result<String> {
    let path = safe_path(root, relative)?;
    let file = fs::File::open(path).map_err(err)?;
    let mut data = Vec::new();
    file.take((PREVIEW_LIMIT + 1) as u64)
        .read_to_end(&mut data)
        .map_err(err)?;
    let truncated = data.len() > PREVIEW_LIMIT;
    data.truncate(PREVIEW_LIMIT);
    Ok(text_preview(&data, truncated))
}

pub fn previous_file(root: &Path, relative: &str) -> Result<String> {
    safe_path(root, relative)?;
    let repo = gix::open(root).map_err(err)?;
    if repo.head().map_err(err)?.is_unborn() {
        return Ok(String::new());
    }
    let tree = repo.head_tree().map_err(err)?;
    let Some(entry) = tree.lookup_entry_by_path(relative).map_err(err)? else {
        return Ok(String::new());
    };
    if repo.find_header(entry.object_id()).map_err(err)?.size() > PREVIEW_LIMIT as u64 {
        return Ok("[Committed file exceeds the 256 KiB preview limit]".into());
    }
    let object = entry.object().map_err(err)?;
    if object.kind != gix::object::Kind::Blob {
        return Ok("Submodule or directory".into());
    }
    Ok(text_preview(
        &object.data[..object.data.len().min(PREVIEW_LIMIT)],
        object.data.len() > PREVIEW_LIMIT,
    ))
}

pub fn commit_details(root: &Path, id: &str) -> Result<String> {
    let repo = gix::open(root).map_err(err)?;
    let id = gix::ObjectId::from_hex(id.as_bytes()).map_err(err)?;
    let commit = repo.find_commit(id).map_err(err)?;
    let author = commit.author().map_err(err)?;
    Ok(format!(
        "Commit: {}\nAuthor: {} <{}>\n\n{}",
        commit.id,
        author.name,
        author.email,
        commit.message_raw().map_err(err)?
    ))
}

fn writable(repo: &gix::Repository) -> Result<()> {
    if ["MERGE_HEAD", "rebase-merge", "rebase-apply"]
        .iter()
        .any(|name| repo.git_dir().join(name).exists())
    {
        return Err("Finish the active operation in Git actions > Conflicts before changing the index or branch.".into());
    }

    if repo.git_dir() != repo.common_dir() {
        return Err("Writing linked worktrees is not supported in this build.".into());
    }
    for marker in [
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "rebase-merge",
        "rebase-apply",
    ] {
        if repo.git_dir().join(marker).exists() {
            return Err("Finish the existing merge or rebase in your original app first.".into());
        }
    }
    if repo
        .config_snapshot()
        .boolean("commit.gpgSign")
        .unwrap_or(false)
    {
        return Err("Signed commits are not supported in this build.".into());
    }
    if repo.config_snapshot().string("core.hooksPath").is_some() {
        return Err("Custom hooks are not supported in this build.".into());
    }
    if let Ok(hooks) = fs::read_dir(repo.git_dir().join("hooks")) {
        for hook in hooks.flatten() {
            let name = hook.file_name();
            if !name.to_string_lossy().ends_with(".sample") && name != "docs.url" {
                return Err("Repository hooks require the original app in this build.".into());
            }
        }
    }
    Ok(())
}

pub fn stage_file(root: &Path, relative: &str) -> Result<()> {
    set_files_staged(root, &[relative.to_owned()], true)
}

/// เปลี่ยนทั้งชุดภายใต้ล็อกเดียว หากไฟล์ใดผิดพลาดจะไม่เขียนดัชนีแม้แต่บางส่วน
pub fn set_files_staged(root: &Path, paths: &[String], checked: bool) -> Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    let targets: BTreeMap<_, _> = paths
        .iter()
        .map(|p| Ok((p.clone(), safe_entry_path(root, p)?)))
        .collect::<Result<_>>()?;
    let repo = gix::open(root).map_err(err)?;
    writable(&repo)?;
    let mut lock = gix_lock::File::acquire_to_update_resource(
        repo.index_path(),
        gix_lock::acquire::Fail::Immediately,
        None,
    )
    .map_err(err)?;
    let index = repo.index_or_empty().map_err(err)?;
    if index.is_sparse()
        || index
            .entries()
            .iter()
            .any(|e| e.mode.is_sparse() || e.stage_raw() != 0)
    {
        return Err(
            "Resolve conflicts and disable sparse indexes before changing selection.".into(),
        );
    }
    let mut state = gix::index::State::new(repo.object_hash());
    for entry in index.entries() {
        if !targets.contains_key(entry.path(&index).to_str_lossy().as_ref()) {
            state.dangerously_push_entry(
                entry.stat,
                entry.id,
                entry.flags,
                entry.mode,
                entry.path(&index),
            );
        }
    }
    if checked {
        for (relative, target) in &targets {
            let mode = index
                .entry_by_path(relative.as_bytes().as_bstr())
                .map_or(gix::index::entry::Mode::FILE, |e| e.mode);
            match fs::symlink_metadata(target) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    let destination = fs::read_link(target).map_err(err)?;
                    let text = destination
                        .to_str()
                        .ok_or("Link target is not valid UTF-8.")?;
                    let blob = repo.write_blob(text.as_bytes()).map_err(err)?;
                    state.dangerously_push_entry(
                        Default::default(),
                        blob.detach(),
                        gix::index::entry::Flags::empty(),
                        gix::index::entry::Mode::SYMLINK,
                        relative.as_bytes().as_bstr(),
                    );
                }
                Ok(meta) => {
                    if !meta.is_file()
                        || meta.file_type().is_symlink()
                        || mode == gix::index::entry::Mode::COMMIT
                        || mode == gix::index::entry::Mode::SYMLINK
                    {
                        return Err(
                            "Staging links, submodules and directories is not supported yet."
                                .into(),
                        );
                    }
                    if meta.len() > 16 * 1024 * 1024 {
                        return Err("This build stages files up to 16 MiB.".into());
                    }
                    let file = fs::File::open(target).map_err(err)?;
                    // ใช้กฎ Git จริงสำหรับ CRLF, text, eol และ encoding โดยไม่เรียกโปรแกรมภายนอก
                    let (pipeline, filter_index) = repo.filter_pipeline(None).map_err(err)?;
                    let (_, mut cache) = pipeline.into_parts();
                    let mut attributes = gix::attrs::search::Outcome::default();
                    attributes.initialize_with_selection(&Default::default(), ["filter"]);
                    cache
                        .at_path(Path::new(relative), None, &repo.objects)
                        .map_err(err)?
                        .matching_attributes(&mut attributes);
                    if attributes.iter_selected().any(|m| {
                        matches!(
                            m.assignment.state,
                            gix::attrs::StateRef::Set | gix::attrs::StateRef::Value(_)
                        )
                    }) {
                        return Err(format!("{relative}: external filters (including LFS) are not supported; selection was not changed."));
                    }
                    let mut pipeline = gix::filter::Pipeline::new(&repo, cache).map_err(err)?;
                    let mut converted = pipeline
                        .convert_to_git(file, Path::new(relative), &filter_index)
                        .map_err(err)?;
                    let blob = repo.write_blob_stream(&mut converted).map_err(err)?;
                    state.dangerously_push_entry(
                        Default::default(),
                        blob.detach(),
                        gix::index::entry::Flags::empty(),
                        mode,
                        relative.as_bytes().as_bstr(),
                    );
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(err(error)),
            }
        }
    } else if !repo.head().map_err(err)?.is_unborn() {
        let tree = repo.head_tree().map_err(err)?;
        let base = gix::index::State::from_tree(&tree.id, &repo.objects, Default::default())
            .map_err(err)?;
        for entry in base.entries() {
            if targets.contains_key(entry.path(&base).to_str_lossy().as_ref()) {
                state.dangerously_push_entry(
                    entry.stat,
                    entry.id,
                    entry.flags,
                    entry.mode,
                    entry.path(&base),
                );
            }
        }
    }
    state.sort_entries();
    gix::index::File::from_state(state, repo.index_path())
        .write_to(&mut lock, Default::default())
        .map_err(err)?;
    lock.commit().map_err(err)?;
    Ok(())
}

pub fn commit_staged(root: &Path, message: &str, name: &str, email: &str) -> Result<String> {
    if message.trim().is_empty() || name.trim().is_empty() || email.trim().is_empty() {
        return Err("Enter a summary, author name and email.".into());
    }
    if [name, email]
        .iter()
        .any(|s| s.contains(['\n', '\r', '<', '>']))
    {
        return Err("Author details contain invalid characters.".into());
    }
    let repo = gix::open(root).map_err(err)?;
    writable(&repo)?;
    let _lock = gix_lock::File::acquire_to_update_resource(
        repo.index_path(),
        gix_lock::acquire::Fail::Immediately,
        None,
    )
    .map_err(err)?;
    let index = repo.index_or_empty().map_err(err)?;
    let mut tree = repo
        .edit_tree(gix::ObjectId::empty_tree(repo.object_hash()))
        .map_err(err)?;
    for entry in index.entries() {
        if entry.stage_raw() != 0 {
            return Err("Unresolved conflicts cannot be committed.".into());
        }
        if entry
            .flags
            .contains(gix::index::entry::Flags::INTENT_TO_ADD)
        {
            return Err("Stage or remove intent-to-add entries before committing.".into());
        }
        let mode = entry
            .mode
            .to_tree_entry_mode()
            .ok_or("Unsupported index mode.")?;
        if mode.is_tree() {
            return Err("Sparse indexes are not supported yet.".into());
        }
        tree.upsert(entry.path(&index), mode.kind(), entry.id)
            .map_err(err)?;
    }
    let tree = tree.write().map_err(err)?.detach();
    if tree == repo.head_tree_id_or_empty().map_err(err)?.detach() {
        return Err("No staged changes to commit.".into());
    }
    let parents: Vec<gix::ObjectId> = if repo.head().map_err(err)?.is_unborn() {
        Vec::new()
    } else {
        vec![repo.head_id().map_err(err)?.detach()]
    };
    let signature = gix::actor::Signature {
        name: name.trim().into(),
        email: email.trim().into(),
        time: gix::date::Time::now_utc(),
    };
    let mut author_time = Default::default();
    let mut committer_time = Default::default();
    let id = repo
        .commit_as(
            signature.to_ref(&mut committer_time),
            signature.to_ref(&mut author_time),
            "HEAD",
            message.trim(),
            tree,
            parents,
        )
        .map_err(err)?;
    Ok(id.to_string())
}

pub fn create_branch(root: &Path, name: &str) -> Result<()> {
    if name.trim().is_empty() || name.starts_with('-') || name == "HEAD" {
        return Err("Enter a valid branch name.".into());
    }
    let repo = gix::open(root).map_err(err)?;
    let id = repo.head_id().map_err(err)?;
    if repo
        .try_find_reference(format!("refs/heads/{name}").as_str())
        .map_err(err)?
        .is_some()
    {
        return Err("That branch already exists.".into());
    }
    repo.reference(
        format!("refs/heads/{name}").as_str(),
        id,
        gix::refs::transaction::PreviousValue::MustNotExist,
        "branch: created by Branchlight",
    )
    .map_err(err)?;
    Ok(())
}

/// สลับสาขาของคลังไฟล์ปกติที่สะอาด พร้อมสำรองข้อมูลเพื่อย้อนกลับเมื่อเขียนไม่สำเร็จ
pub fn switch_branch(root: &Path, name: &str) -> Result<()> {
    use std::io::Write;
    let canonical_root = root.canonicalize().map_err(err)?;
    let root = canonical_root.as_path();
    let repo = gix::open(root).map_err(err)?;
    writable(&repo)?;
    if repo.common_dir().join("worktrees").exists() {
        return Err("Branch switching with linked worktrees is not supported yet.".into());
    }
    let config = repo.config_snapshot();
    if config
        .string("core.autocrlf")
        .is_some_and(|v| v.as_ref() != b"false".as_bstr())
        || config.string("core.attributesFile").is_some()
        || repo.git_dir().join("info/attributes").exists()
        || config.boolean("core.sparseCheckout").unwrap_or(false)
    {
        return Err(
            "Switching repositories with filters or sparse checkout is not supported yet.".into(),
        );
    }
    let reference = repo
        .find_reference(format!("refs/heads/{name}").as_str())
        .map_err(err)?;
    let tree = reference
        .id()
        .object()
        .map_err(err)?
        .try_into_commit()
        .map_err(err)?
        .tree_id()
        .map_err(err)?;
    let next =
        gix::index::State::from_tree(&tree, &repo.objects, Default::default()).map_err(err)?;
    let mut head_lock = gix_lock::File::acquire_to_update_resource(
        repo.git_dir().join("HEAD"),
        gix_lock::acquire::Fail::Immediately,
        None,
    )
    .map_err(err)?;
    let mut index_lock = gix_lock::File::acquire_to_update_resource(
        repo.index_path(),
        gix_lock::acquire::Fail::Immediately,
        None,
    )
    .map_err(err)?;
    let old = repo.index_or_empty().map_err(err)?;
    if old.is_sparse()
        || old.entries().iter().any(|e| {
            e.stage_raw() != 0
                || e.flags.intersects(
                    gix::index::entry::Flags::SKIP_WORKTREE
                        | gix::index::entry::Flags::ASSUME_VALID,
                )
        })
    {
        return Err(
            "Resolve conflicts and disable sparse/assume-unchanged settings before switching."
                .into(),
        );
    }
    let status = inspect(root)?;
    if !status.changes.is_empty() || status.truncated {
        return Err(
            "Commit your changes before switching branches. Your files were not changed.".into(),
        );
    }
    let mut backups = BTreeMap::<PathBuf, Option<Vec<u8>>>::new();
    let mut contents = BTreeMap::<PathBuf, Vec<u8>>::new();
    let mut total = 0u64;
    let mut path_spellings = BTreeMap::<String, String>::new();
    for state in [&*old, &next] {
        for entry in state.entries() {
            if entry.mode != gix::index::entry::Mode::FILE {
                return Err(
                    "Switching links, executable files and submodules is not supported yet.".into(),
                );
            }
            let relative = entry.path(state).to_str().map_err(err)?;
            // ปฏิเสธทั้งชื่อไฟล์และโฟลเดอร์ที่ต่างกันเฉพาะตัวพิมพ์ก่อนเริ่มเขียน
            let mut prefix = String::new();
            for component in relative.split('/') {
                if !prefix.is_empty() {
                    prefix.push('/');
                }
                prefix.push_str(component);
                for key in [
                    format!("lower:{}", prefix.to_lowercase()),
                    format!("upper:{}", prefix.to_uppercase()),
                ] {
                    if let Some(previous) = path_spellings.insert(key, prefix.clone()) {
                        if previous != prefix {
                            return Err("Case-only file or directory names cannot be switched safely in this build.".into());
                        }
                    }
                }
            }
            if relative
                .split('/')
                .any(|p| p.eq_ignore_ascii_case(".gitattributes"))
            {
                return Err(
                    "Switching repositories with attribute filters is not supported yet.".into(),
                );
            }
            let target = safe_path(root, relative)?;
            let mut parent = target.parent();
            while let Some(dir) = parent {
                if dir.join(".gitattributes").exists() {
                    return Err("Switching with attribute filters is not supported yet.".into());
                }
                if dir == root {
                    break;
                }
                if let Ok(meta) = fs::symlink_metadata(dir) {
                    if !meta.is_dir() || meta.file_type().is_symlink() {
                        return Err(
                            "A directory path conflicts with an existing file or link.".into()
                        );
                    }
                }
                parent = dir.parent();
            }
            if let std::collections::btree_map::Entry::Vacant(slot) = backups.entry(target.clone())
            {
                let data = if let Ok(meta) = fs::symlink_metadata(&target) {
                    if !meta.is_file()
                        || meta.file_type().is_symlink()
                        || meta.permissions().readonly()
                    {
                        return Err("A target file is read-only, a directory or a link.".into());
                    }
                    if !old
                        .entries()
                        .iter()
                        .any(|e| e.path(&old) == entry.path(state))
                    {
                        return Err("An untracked or ignored file would be overwritten.".into());
                    }
                    total += meta.len();
                    if total > 64 * 1024 * 1024 {
                        return Err("This build switches repositories with at most 64 MiB of affected files.".into());
                    }
                    Some(fs::read(&target).map_err(err)?)
                } else {
                    None
                };
                slot.insert(data);
            }
        }
    }
    for entry in next.entries() {
        let size = repo.find_header(entry.id).map_err(err)?.size();
        total += size;
        if total > 64 * 1024 * 1024 {
            return Err(
                "This build switches repositories with at most 64 MiB of affected files.".into(),
            );
        }
        contents.insert(
            safe_path(root, entry.path(&next).to_str().map_err(err)?)?,
            repo.find_blob(entry.id).map_err(err)?.data.clone(),
        );
    }
    let old_index = fs::read(repo.index_path()).map_err(err)?;
    gix::index::File::from_state(next, repo.index_path())
        .write_to(&mut index_lock, Default::default())
        .map_err(err)?;
    writeln!(head_lock, "ref: refs/heads/{name}").map_err(err)?;
    let result = (|| -> Result<()> {
        for (target, bytes) in &contents {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(err)?;
            }
            fs::write(target, bytes).map_err(err)?;
        }
        for target in backups.keys().filter(|p| !contents.contains_key(*p)) {
            fs::remove_file(target).map_err(err)?;
        }
        index_lock.commit().map_err(err)?;
        head_lock.commit().map_err(err)?;
        Ok(())
    })();
    if let Err(error) = result {
        let mut failures = Vec::new();
        for (target, bytes) in backups {
            let restored = match bytes {
                Some(bytes) => fs::write(&target, bytes),
                None if target.exists() => fs::remove_file(&target),
                None => Ok(()),
            };
            if let Err(e) = restored {
                failures.push(format!("{}: {e}", target.display()));
            }
        }
        if let Err(e) = fs::write(repo.index_path(), old_index) {
            failures.push(e.to_string());
        }
        return Err(if failures.is_empty() {
            format!("Branch switch failed and was rolled back: {error}")
        } else {
            format!(
                "Branch switch failed: {error}. Recovery errors: {}",
                failures.join("; ")
            )
        });
    }
    Ok(())
}

/// ลบเฉพาะสาขาที่สร้างในคำสั่งนี้หากสลับไม่สำเร็จ
pub fn create_and_switch_branch(root: &Path, name: &str) -> Result<()> {
    create_branch(root, name)?;
    if let Err(error) = switch_branch(root, name) {
        let repo = gix::open(root).map_err(err)?;
        let reference = repo
            .find_reference(format!("refs/heads/{name}").as_str())
            .map_err(err)?;
        reference
            .delete()
            .map_err(|e| format!("{error}; could not remove the new branch: {e}"))?;
        return Err(error);
    }
    Ok(())
}

/// รายการไฟล์ที่เปลี่ยนจากพาเรนต์แรก โดยไม่อ่านหรือแก้ไฟล์ในโฟลเดอร์งาน
#[derive(Clone, Debug)]
pub struct CommitFile {
    pub path: String,
    pub kind: &'static str,
    pub before: Option<String>,
    pub after: Option<String>,
}
pub fn commit_files(root: &Path, id: &str) -> Result<Vec<CommitFile>> {
    let repo = gix::open(root).map_err(err)?;
    let commit = repo
        .find_commit(gix::ObjectId::from_hex(id.as_bytes()).map_err(err)?)
        .map_err(err)?;
    let tree = commit.tree_id().map_err(err)?.detach();
    let parent = commit
        .parent_ids()
        .next()
        .map(|id| {
            repo.find_commit(id)
                .map_err(err)
                .and_then(|c| c.tree_id().map(|id| id.detach()).map_err(err))
        })
        .transpose()
        .map_err(err)?;
    changed_tree_files(&repo, parent, tree)
}

pub fn compare_commits(root: &Path, base: &str, target: &str) -> Result<Vec<CommitFile>> {
    let repo = gix::open(root).map_err(err)?;
    let tree = |sha: &str| -> Result<gix::ObjectId> {
        let id = gix::ObjectId::from_hex(sha.as_bytes()).map_err(err)?;
        Ok(repo
            .find_commit(id)
            .map_err(err)?
            .tree_id()
            .map_err(err)?
            .detach())
    };
    changed_tree_files(&repo, Some(tree(base)?), tree(target)?)
}

fn changed_tree_files(
    repo: &gix::Repository,
    parent: Option<gix::ObjectId>,
    tree: gix::ObjectId,
) -> Result<Vec<CommitFile>> {
    if parent == Some(tree) {
        return Ok(Vec::new());
    }
    let entries = |tree: gix::ObjectId| -> Result<BTreeMap<String, (gix::ObjectId, gix::index::entry::Mode)>> {
        let index = gix::index::State::from_tree(&tree, &repo.objects, Default::default()).map_err(err)?;
        Ok(index.entries().iter().map(|e| (e.path(&index).to_str_lossy().into_owned(), (e.id, e.mode))).collect())
    };
    let old = parent.map(entries).transpose()?.unwrap_or_default();
    let new = entries(tree)?;
    let paths: std::collections::BTreeSet<_> = old.keys().chain(new.keys()).collect();
    let mut result = Vec::new();
    for path in paths {
        let before = old.get(path);
        let after = new.get(path);
        if before == after {
            continue;
        }
        if result.len() >= CHANGE_LIMIT {
            return Err("This commit exceeds the 10,000 file preview limit.".into());
        }
        result.push(CommitFile {
            path: path.clone(),
            kind: if before.is_none() {
                "Added"
            } else if after.is_none() {
                "Deleted"
            } else {
                "Modified"
            },
            before: before.map(|(id, _)| id.to_string()),
            after: after.map(|(id, _)| id.to_string()),
        });
    }
    Ok(result)
}
/// จำกัดขนาดก่อนโหลดบล็อบ เพื่อไม่ให้ภาพหรือไฟล์ขนาดใหญ่กินหน่วยความจำทั้งหมด
pub fn committed_file(root: &Path, id: Option<&str>) -> Result<Vec<u8>> {
    let Some(id) = id else {
        return Ok(Vec::new());
    };
    let repo = gix::open(root).map_err(err)?;
    let id = gix::ObjectId::from_hex(id.as_bytes()).map_err(err)?;
    if repo.find_header(id).map_err(err)?.size() > 8 * 1024 * 1024 {
        return Err("This file exceeds the 8 MiB preview limit.".into());
    }
    let object = repo.find_object(id).map_err(err)?;
    if object.kind != gix::object::Kind::Blob {
        return Err("Submodule preview is unavailable.".into());
    }
    Ok(object.data.clone())
}

/// คืนไบต์จริงทั้งสองฝั่ง ไม่แทรกข้อความแจ้งสถานะลงในผลต่าง
pub fn working_versions(root: &Path, relative: &str) -> Result<(Vec<u8>, Vec<u8>)> {
    let path = safe_entry_path(root, relative)?;
    let repo = gix::open(root).map_err(err)?;
    let before = if repo.head().map_err(err)?.is_unborn() {
        Vec::new()
    } else {
        let tree = repo.head_tree().map_err(err)?;
        let id = tree
            .lookup_entry_by_path(relative)
            .map_err(err)?
            .map(|e| e.object_id().to_string());
        committed_file(root, id.as_deref())?
    };
    if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
        let destination = fs::read_link(&path).map_err(err)?;
        let text = destination
            .to_str()
            .ok_or("Link target is not valid UTF-8.")?;
        return Ok((before, text.as_bytes().to_vec()));
    }
    let after = match fs::File::open(path) {
        Ok(file) => {
            let mut data = Vec::new();
            file.take(8 * 1024 * 1024 + 1)
                .read_to_end(&mut data)
                .map_err(err)?;
            if data.len() > 8 * 1024 * 1024 {
                return Err("This file exceeds the 8 MiB preview limit.".into());
            }
            data
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(err(e)),
    };
    Ok((before, after))
}

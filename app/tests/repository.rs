use branchlight::repository::{commit_staged, create_branch, stage_file};
use branchlight::repository::{history, initialize, inspect, read_file};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

fn temporary() -> PathBuf {
    // นาฬิกา Windows อาจคืนค่าเดียวกันในเทสต์ขนาน จึงเพิ่มลำดับที่ไม่ซ้ำในโปรเซส
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "branchlight-test-{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn rejects_non_repository_without_creating_git_data() {
    let path = temporary();
    assert!(inspect(&path).is_err());
    assert!(!path.join(".git").exists());
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn initializes_and_reads_unborn_repository() {
    let path = temporary();
    initialize(&path).unwrap();
    let snapshot = inspect(&path).unwrap();
    assert!(!snapshot.branch.is_empty());
    assert!(history(&path).unwrap().is_empty());
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn file_preview_is_bounded_and_rejects_path_escape() {
    let path = temporary();
    initialize(&path).unwrap();
    fs::write(path.join("hello.txt"), "hello\nworld\n").unwrap();
    assert!(read_file(&path, "hello.txt").unwrap().contains("hello"));
    assert!(read_file(&path, "../outside.txt").is_err());
    fs::write(path.join("binary"), [0, 1, 2, 0]).unwrap();
    assert!(read_file(&path, "binary").unwrap().contains("Binary"));
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn stage_commit_history_and_branch_roundtrip() {
    let path = temporary();
    initialize(&path).unwrap();
    fs::write(
        path.join(".git/config"),
        "[core]\nrepositoryformatversion = 0\nfilemode = false\nbare = false\nautocrlf = false\n",
    )
    .unwrap();
    fs::write(path.join("hello.txt"), "first\n").unwrap();
    stage_file(&path, "hello.txt").unwrap();
    assert!(inspect(&path)
        .unwrap()
        .changes
        .iter()
        .any(|c| c.path == "hello.txt" && c.staged));
    let id = commit_staged(&path, "First snapshot", "Tester", "tester@example.invalid").unwrap();
    assert_eq!(history(&path).unwrap()[0].id, id);
    assert!(inspect(&path).unwrap().changes.is_empty());
    fs::write(path.join("hello.txt"), "second\n").unwrap();
    stage_file(&path, "hello.txt").unwrap();
    fs::write(path.join("hello.txt"), "third, unstaged\n").unwrap();
    commit_staged(&path, "Second snapshot", "Tester", "tester@example.invalid").unwrap();
    assert_eq!(
        branchlight::repository::previous_file(&path, "hello.txt").unwrap(),
        "second\n"
    );
    assert_eq!(history(&path).unwrap().len(), 2);
    assert_eq!(
        fs::read_to_string(path.join("hello.txt")).unwrap(),
        "third, unstaged\n"
    );
    create_branch(&path, "feature/example").unwrap();
    assert!(inspect(&path)
        .unwrap()
        .branches
        .contains(&"feature/example".to_owned()));
    assert!(create_branch(&path, "feature/example").is_err());
    assert!(commit_staged(&path, "   ", "Tester", "tester@example.invalid").is_err());
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn index_lock_and_attributes_are_respected() {
    let path = temporary();
    initialize(&path).unwrap();
    fs::write(path.join("example.txt"), "test").unwrap();
    fs::write(path.join(".git/index.lock"), "other app").unwrap();
    assert!(stage_file(&path, "example.txt").is_err());
    assert_eq!(
        fs::read_to_string(path.join(".git/index.lock")).unwrap(),
        "other app"
    );
    fs::remove_file(path.join(".git/index.lock")).unwrap();
    fs::write(path.join(".gitattributes"), "* filter=lfs").unwrap();
    assert!(stage_file(&path, "example.txt").is_err());
    assert!(!path.join(".git/index.lock").exists());
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn selection_supports_windows_line_endings_and_text_attributes() {
    for setting in ["true", "input", "false"] {
        let path = plain_repository();
        let config = fs::read_to_string(path.join(".git/config"))
            .unwrap()
            .replace("autocrlf=false", &format!("autocrlf={setting}"));
        fs::write(path.join(".git/config"), config).unwrap();
        fs::write(
            path.join(".gitattributes"),
            "*.txt text eol=lf\n*.bin -text\n",
        )
        .unwrap();
        fs::write(path.join("one.txt"), b"one\r\ntwo\r\n").unwrap();
        fs::write(path.join("two.bin"), b"\0binary\r\n").unwrap();
        stage_file(&path, "one.txt").unwrap();
        stage_file(&path, "two.bin").unwrap();
        assert_eq!(
            inspect(&path)
                .unwrap()
                .changes
                .iter()
                .filter(|f| f.staged)
                .count(),
            2
        );
        branchlight::repository::unstage_file(&path, "two.bin").unwrap();
        commit_staged(&path, "Selected file", "Tester", "test@example.com").unwrap();
        assert_eq!(
            branchlight::repository::previous_file(&path, "one.txt").unwrap(),
            "one\ntwo\n"
        );
        assert_eq!(fs::read(path.join("one.txt")).unwrap(), b"one\r\ntwo\r\n");
        stage_file(&path, "two.bin").unwrap();
        commit_staged(&path, "Binary", "Tester", "test@example.com").unwrap();
        let (before, after) = branchlight::repository::working_versions(&path, "two.bin").unwrap();
        assert_eq!(before, after);
        fs::remove_dir_all(path).unwrap();
    }
}

#[test]
fn bulk_selection_is_atomic_and_preserves_unselected_files() {
    use branchlight::repository::set_files_staged;
    let path = plain_repository();
    fs::write(path.join("one.txt"), "one").unwrap();
    fs::write(path.join("two.txt"), "two").unwrap();
    fs::write(path.join("z-bad.bin"), "filtered").unwrap();
    fs::write(path.join(".gitattributes"), "*.bin filter=lfs\n").unwrap();
    stage_file(&path, "two.txt").unwrap();
    let original = fs::read(path.join(".git/index")).unwrap();
    assert!(set_files_staged(&path, &["one.txt".into(), "z-bad.bin".into()], true).is_err());
    assert_eq!(fs::read(path.join(".git/index")).unwrap(), original);
    assert!(!path.join(".git/index.lock").exists());
    set_files_staged(&path, &["one.txt".into(), "two.txt".into()], true).unwrap();
    assert_eq!(
        inspect(&path)
            .unwrap()
            .changes
            .iter()
            .filter(|f| f.staged)
            .count(),
        2
    );
    set_files_staged(&path, &["one.txt".into(), "two.txt".into()], false).unwrap();
    assert!(!inspect(&path).unwrap().changes.iter().any(|f| f.staged));
    assert_eq!(fs::read_to_string(path.join("one.txt")).unwrap(), "one");
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn global_and_nested_attributes_are_applied_without_changing_working_bytes() {
    let path = plain_repository();
    let config_path = path.join(".git/config");
    let config = fs::read_to_string(&config_path).unwrap();
    let attributes = path.join(".git/global-attributes");
    fs::write(&attributes, "*.txt text eol=lf\n").unwrap();
    fs::write(
        config_path,
        format!(
            "{config}attributesFile=\"{}\"\n",
            attributes.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    fs::create_dir(path.join("nested")).unwrap();
    fs::write(path.join("nested/.gitattributes"), "*.txt -text\n").unwrap();
    fs::write(path.join("global.txt"), b"global\r\n").unwrap();
    fs::write(path.join("nested/local.txt"), b"local\r\n").unwrap();
    branchlight::repository::set_files_staged(
        &path,
        &["global.txt".into(), "nested/local.txt".into()],
        true,
    )
    .unwrap();
    commit_staged(&path, "Attributes", "Tester", "test@example.com").unwrap();
    assert_eq!(
        branchlight::repository::previous_file(&path, "global.txt").unwrap(),
        "global\n"
    );
    assert_eq!(
        branchlight::repository::previous_file(&path, "nested/local.txt").unwrap(),
        "local\r\n"
    );
    assert_eq!(fs::read(path.join("global.txt")).unwrap(), b"global\r\n");
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn link_selection_and_preview_store_target_without_reading_it() {
    let path = plain_repository();
    let outside = temporary();
    fs::write(outside.join("secret.txt"), "must not be read or changed").unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(&outside, path.join("skill-link")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, path.join("skill-link")).unwrap();
    stage_file(&path, "skill-link").unwrap();
    let (_, after) = branchlight::repository::working_versions(&path, "skill-link").unwrap();
    assert_eq!(
        String::from_utf8(after.clone()).unwrap(),
        outside.to_string_lossy()
    );
    commit_staged(&path, "Link", "Tester", "test@example.com").unwrap();
    let (before, _) = branchlight::repository::working_versions(&path, "skill-link").unwrap();
    assert_eq!(before, after);
    assert!(stage_file(&path, "skill-link/secret.txt").is_err());
    assert_eq!(
        fs::read_to_string(outside.join("secret.txt")).unwrap(),
        "must not be read or changed"
    );
    #[cfg(windows)]
    fs::remove_dir(path.join("skill-link")).unwrap();
    #[cfg(unix)]
    fs::remove_file(path.join("skill-link")).unwrap();
    fs::remove_dir_all(path).unwrap();
    fs::remove_dir_all(outside).unwrap();
}

fn plain_repository() -> PathBuf {
    let path = temporary();
    initialize(&path).unwrap();
    fs::write(
        path.join(".git/config"),
        "[core]\nrepositoryformatversion=0\nbare=false\nfilemode=false\nautocrlf=false\n",
    )
    .unwrap();
    path
}

fn index_entry(
    path: &std::path::Path,
    name: &str,
    flags: gix::index::entry::Flags,
    mode: gix::index::entry::Mode,
) {
    let repo = gix::open(path).unwrap();
    let blob = repo.write_blob(b"").unwrap();
    let mut state = gix::index::State::new(repo.object_hash());
    state.dangerously_push_entry(Default::default(), blob.detach(), flags, mode, name.into());
    let mut index = gix::index::File::from_state(state, repo.index_path());
    index.write(Default::default()).unwrap();
}

#[test]
fn intent_to_add_is_not_silently_committed() {
    let path = plain_repository();
    fs::write(path.join("later.txt"), "not staged").unwrap();
    index_entry(
        &path,
        "later.txt",
        gix::index::entry::Flags::INTENT_TO_ADD | gix::index::entry::Flags::EXTENDED,
        gix::index::entry::Mode::FILE,
    );
    let before = fs::read(path.join(".git/index")).unwrap();
    assert!(commit_staged(
        &path,
        "Do not include intent to add",
        "Tester",
        "test@example.invalid"
    )
    .is_err());
    assert_eq!(fs::read(path.join(".git/index")).unwrap(), before);
    assert!(history(&path).unwrap().is_empty());
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn symlink_index_mode_cannot_be_reused_for_regular_file() {
    let path = plain_repository();
    fs::write(path.join("link"), "ordinary file").unwrap();
    index_entry(
        &path,
        "link",
        gix::index::entry::Flags::empty(),
        gix::index::entry::Mode::SYMLINK,
    );
    let before = fs::read(path.join(".git/index")).unwrap();
    assert!(stage_file(&path, "link").is_err());
    assert_eq!(fs::read(path.join(".git/index")).unwrap(), before);
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn oversized_previews_are_bounded_in_worktree_and_head() {
    let path = plain_repository();
    fs::write(path.join("large.txt"), vec![b'x'; repository_limit() + 1]).unwrap();
    let text = read_file(&path, "large.txt").unwrap();
    assert!(text.len() < repository_limit() + 100);
    assert!(text.contains("limited"));
    stage_file(&path, "large.txt").unwrap();
    commit_staged(&path, "Large file", "Tester", "test@example.invalid").unwrap();
    assert!(branchlight::repository::previous_file(&path, "large.txt")
        .unwrap()
        .contains("exceeds"));
    fs::remove_dir_all(path).unwrap();
}
fn repository_limit() -> usize {
    branchlight::repository::PREVIEW_LIMIT
}

#[test]
fn tracked_deletion_and_unrelated_staged_file_are_preserved() {
    let path = plain_repository();
    for name in ["a.txt", "b.txt"] {
        fs::write(path.join(name), name).unwrap();
        stage_file(&path, name).unwrap();
    }
    commit_staged(&path, "Both files", "Tester", "test@example.invalid").unwrap();
    fs::remove_file(path.join("a.txt")).unwrap();
    stage_file(&path, "a.txt").unwrap();
    commit_staged(&path, "Delete a", "Tester", "test@example.invalid").unwrap();
    assert!(inspect(&path).unwrap().changes.is_empty());
    assert_eq!(
        branchlight::repository::previous_file(&path, "b.txt").unwrap(),
        "b.txt"
    );
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn in_progress_merge_and_active_hooks_prevent_writes() {
    let path = plain_repository();
    fs::write(path.join("file.txt"), "test").unwrap();
    fs::write(path.join(".git/MERGE_HEAD"), "unfinished").unwrap();
    assert!(stage_file(&path, "file.txt").is_err());
    fs::remove_file(path.join(".git/MERGE_HEAD")).unwrap();
    fs::write(path.join(".git/hooks/pre-commit"), "hook").unwrap();
    assert!(stage_file(&path, "file.txt").is_err());
    assert!(!path.join(".git/index").exists());
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn linked_worktree_is_readable_but_writes_are_rejected() {
    let path = plain_repository();
    let worktree = temporary();
    let admin = path.join(".git/worktrees/linked");
    fs::create_dir_all(&admin).unwrap();
    fs::write(admin.join("commondir"), "../..\n").unwrap();
    fs::write(admin.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(
        admin.join("gitdir"),
        worktree.join(".git").to_str().unwrap(),
    )
    .unwrap();
    fs::write(
        worktree.join(".git"),
        format!("gitdir: {}\n", admin.display()),
    )
    .unwrap();
    fs::write(worktree.join("a.txt"), "test").unwrap();
    assert!(inspect(&worktree).is_ok());
    assert!(stage_file(&worktree, "a.txt")
        .unwrap_err()
        .contains("linked worktrees"));
    fs::remove_dir_all(worktree).unwrap();
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn conflicting_index_is_never_written_or_committed() {
    let path = plain_repository();
    fs::write(path.join("conflict.txt"), "unresolved").unwrap();
    index_entry(
        &path,
        "conflict.txt",
        gix::index::entry::Flags::from_bits_retain(1 << 12),
        gix::index::entry::Mode::FILE,
    );
    let before = fs::read(path.join(".git/index")).unwrap();
    assert!(stage_file(&path, "conflict.txt").is_err());
    assert!(commit_staged(&path, "No conflicts", "Tester", "test@example.invalid").is_err());
    assert_eq!(fs::read(path.join(".git/index")).unwrap(), before);
    assert!(history(&path).unwrap().is_empty());
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn sparse_directory_entries_cannot_be_rewritten_by_staging() {
    let path = plain_repository();
    fs::write(path.join("file.txt"), "new content").unwrap();
    index_entry(
        &path,
        "collapsed/",
        gix::index::entry::Flags::empty(),
        gix::index::entry::Mode::DIR,
    );
    let before = fs::read(path.join(".git/index")).unwrap();
    assert!(stage_file(&path, "file.txt").is_err());
    assert_eq!(fs::read(path.join(".git/index")).unwrap(), before);
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn switch_branch_changes_files_and_refuses_dirty_work() {
    let path = temporary();
    initialize(&path).unwrap();
    fs::write(
        path.join(".git/config"),
        "[core]\nrepositoryformatversion = 0\nfilemode = false\nbare = false\nautocrlf = false\n",
    )
    .unwrap();
    fs::write(path.join("hello.txt"), "first\n").unwrap();
    stage_file(&path, "hello.txt").unwrap();
    commit_staged(&path, "first", "Test", "test@example.com").unwrap();
    let original = inspect(&path).unwrap().branch;
    create_branch(&path, "other").unwrap();
    fs::write(path.join("hello.txt"), "second\n").unwrap();
    stage_file(&path, "hello.txt").unwrap();
    commit_staged(&path, "second", "Test", "test@example.com").unwrap();
    branchlight::repository::switch_branch(&path, "other").unwrap();
    assert_eq!(
        fs::read_to_string(path.join("hello.txt")).unwrap(),
        "first\n"
    );
    assert_eq!(inspect(&path).unwrap().branch, "other");
    assert!(inspect(&path).unwrap().changes.is_empty());
    fs::write(path.join("hello.txt"), "unsaved").unwrap();
    assert!(branchlight::repository::switch_branch(&path, &original).is_err());
    assert_eq!(
        fs::read_to_string(path.join("hello.txt")).unwrap(),
        "unsaved"
    );
    assert_eq!(inspect(&path).unwrap().branch, "other");
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn switch_refuses_ignored_collision_and_preserves_files() {
    let path = temporary();
    initialize(&path).unwrap();
    fs::write(
        path.join(".git/config"),
        "[core]\nrepositoryformatversion = 0\nfilemode = false\nbare = false\nautocrlf = false\n",
    )
    .unwrap();
    fs::write(path.join("base.txt"), "base").unwrap();
    stage_file(&path, "base.txt").unwrap();
    commit_staged(&path, "base", "Test", "test@example.com").unwrap();
    create_branch(&path, "base").unwrap();
    fs::write(path.join("secret.txt"), "tracked").unwrap();
    stage_file(&path, "secret.txt").unwrap();
    commit_staged(&path, "new file", "Test", "test@example.com").unwrap();
    let original = inspect(&path).unwrap().branch;
    branchlight::repository::switch_branch(&path, "base").unwrap();
    assert!(!path.join("secret.txt").exists());
    fs::write(path.join(".git/info/exclude"), "secret.txt\n").unwrap();
    fs::write(path.join("secret.txt"), "private ignored data").unwrap();
    assert!(branchlight::repository::switch_branch(&path, &original).is_err());
    assert_eq!(
        fs::read_to_string(path.join("secret.txt")).unwrap(),
        "private ignored data"
    );
    assert_eq!(inspect(&path).unwrap().branch, "base");
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn failed_create_and_switch_removes_only_new_branch() {
    let path = temporary();
    initialize(&path).unwrap();
    fs::write(path.join(".git/config"), "[core]\nautocrlf = false\n").unwrap();
    fs::write(path.join("file.txt"), "first").unwrap();
    stage_file(&path, "file.txt").unwrap();
    commit_staged(&path, "first", "Test", "test@example.com").unwrap();
    fs::write(path.join(".git/config"), "[core]\nautocrlf = true\n").unwrap();
    assert!(branchlight::repository::create_and_switch_branch(&path, "rejected").is_err());
    assert!(!inspect(&path)
        .unwrap()
        .branches
        .contains(&"rejected".into()));
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn case_colliding_target_is_rejected_before_any_write() {
    for names in [["A.txt", "a.txt"], ["σ.txt", "ς.txt"]] {
        let path = temporary();
        initialize(&path).unwrap();
        fs::write(path.join(".git/config"), "[core]\nautocrlf = false\n").unwrap();
        fs::write(path.join("base.txt"), "base").unwrap();
        stage_file(&path, "base.txt").unwrap();
        commit_staged(&path, "first", "Test", "test@example.com").unwrap();
        let repo = gix::open(&path).unwrap();
        let mut tree = repo
            .edit_tree(gix::ObjectId::empty_tree(repo.object_hash()))
            .unwrap();
        let blob = repo.write_blob(b"data").unwrap().detach();
        for name in names {
            tree.upsert(name, gix::objs::tree::EntryKind::Blob, blob)
                .unwrap();
        }
        let tree_id = tree.write().unwrap().detach();
        let signature = gix::actor::Signature {
            name: "Test".into(),
            email: "test@example.com".into(),
            time: gix::date::Time::now_utc(),
        };
        let mut a = Default::default();
        let mut b = Default::default();
        repo.commit_as(
            signature.to_ref(&mut a),
            signature.to_ref(&mut b),
            "refs/heads/case",
            "case collision",
            tree_id,
            [repo.head_id().unwrap().detach()],
        )
        .unwrap();
        let before = fs::read(path.join(".git/index")).unwrap();
        assert!(branchlight::repository::switch_branch(&path, "case")
            .unwrap_err()
            .contains("Case-only"));
        assert_eq!(fs::read(path.join(".git/index")).unwrap(), before);
        assert_eq!(fs::read_to_string(path.join("base.txt")).unwrap(), "base");
        assert!(!path.join("A.txt").exists());
        fs::remove_dir_all(path).unwrap();
    }
}

#[test]
fn history_exposes_changed_files_and_actual_versions() {
    use branchlight::repository::{commit_files, committed_file};
    let path = temporary();
    initialize(&path).unwrap();
    fs::write(
        path.join(".git/config"),
        "[core]\nrepositoryformatversion = 0\nfilemode = false\nbare = false\nautocrlf = false\n",
    )
    .unwrap();
    fs::write(path.join("hello.txt"), "old\n").unwrap();
    stage_file(&path, "hello.txt").unwrap();
    let first = commit_staged(&path, "First", "Tester", "test@example.invalid").unwrap();
    let initial = commit_files(&path, &first).unwrap();
    assert_eq!(initial.len(), 1);
    assert_eq!(initial[0].kind, "Added");
    fs::write(path.join("hello.txt"), "new\n").unwrap();
    stage_file(&path, "hello.txt").unwrap();
    let second = commit_staged(&path, "Second", "Tester", "test@example.invalid").unwrap();
    let files = commit_files(&path, &second).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "hello.txt");
    assert_eq!(files[0].kind, "Modified");
    assert_eq!(
        committed_file(&path, files[0].before.as_deref()).unwrap(),
        b"old\n"
    );
    assert_eq!(
        committed_file(&path, files[0].after.as_deref()).unwrap(),
        b"new\n"
    );
    fs::remove_file(path.join("hello.txt")).unwrap();
    stage_file(&path, "hello.txt").unwrap();
    let third = commit_staged(&path, "Delete", "Tester", "test@example.invalid").unwrap();
    assert_eq!(commit_files(&path, &third).unwrap()[0].kind, "Deleted");
    assert!(inspect(&path).unwrap().changes.is_empty());
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn unstage_restores_head_index_without_touching_working_files() {
    use branchlight::repository::unstage_file;
    let root = temporary();
    initialize(&root).unwrap();
    fs::write(root.join(".git/config"), "[core]\nautocrlf = false\n").unwrap();
    fs::write(root.join("a.txt"), "old\n").unwrap();
    stage_file(&root, "a.txt").unwrap();
    commit_staged(&root, "first", "Tester", "test@example.com").unwrap();
    fs::write(root.join("a.txt"), "new\n").unwrap();
    fs::write(root.join("b.txt"), "added\n").unwrap();
    stage_file(&root, "a.txt").unwrap();
    stage_file(&root, "b.txt").unwrap();
    unstage_file(&root, "a.txt").unwrap();
    assert!(
        !inspect(&root)
            .unwrap()
            .changes
            .iter()
            .find(|f| f.path == "a.txt")
            .unwrap()
            .staged
    );
    assert!(
        inspect(&root)
            .unwrap()
            .changes
            .iter()
            .find(|f| f.path == "b.txt")
            .unwrap()
            .staged
    );
    unstage_file(&root, "b.txt").unwrap();
    assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "new\n");
    assert!(root.join("b.txt").exists());
    assert!(commit_staged(&root, "empty", "Tester", "test@example.com").is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn create_form_builds_named_repository_and_preserves_existing_folders() {
    use branchlight::repository::create_repository;
    let parent = temporary();
    assert!(create_repository(&parent, "../escape", "", false, "None", "None").is_err());
    let root = create_repository(&parent, "sample", "Example", true, "Rust", "MIT").unwrap();
    assert_eq!(root, parent.join("sample"));
    assert!(fs::read_to_string(root.join("README.md"))
        .unwrap()
        .contains("Example"));
    assert!(fs::read_to_string(root.join(".gitignore"))
        .unwrap()
        .contains("target"));
    assert!(fs::read_to_string(root.join("LICENSE"))
        .unwrap()
        .contains("MIT License"));
    assert!(create_repository(&parent, "sample", "overwrite", true, "None", "None").is_err());
    assert!(fs::read_to_string(root.join("README.md"))
        .unwrap()
        .contains("Example"));
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn working_versions_preserve_bytes_and_use_empty_side_for_deleted_files() {
    use branchlight::repository::working_versions;
    let root = temporary();
    initialize(&root).unwrap();
    fs::write(root.join(".git/config"), "[core]\nautocrlf = false\n").unwrap();
    fs::write(root.join("binary"), [0, 255, 1]).unwrap();
    assert_eq!(
        working_versions(&root, "binary").unwrap(),
        (vec![], vec![0, 255, 1])
    );
    stage_file(&root, "binary").unwrap();
    commit_staged(&root, "first", "Tester", "t@example.com").unwrap();
    fs::remove_file(root.join("binary")).unwrap();
    assert_eq!(
        working_versions(&root, "binary").unwrap(),
        (vec![0, 255, 1], vec![])
    );
    assert!(working_versions(&root, "../escape").is_err());
    fs::remove_dir_all(root).unwrap();
}

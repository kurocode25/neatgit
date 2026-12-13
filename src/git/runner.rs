//! GitRunner層: Git処理をワーカースレッドで実行し、Messageを送信する責務を負う

use std::{path::PathBuf, sync::mpsc::Sender, thread};

use crate::{
    git::{
        model::{MergeOption, ResetMode},
        service::GitService,
    },
    message::{Message, Operation},
};

///  GitRepositoryの更新処理
pub fn exec_refresh_repository_state(git: GitService, sender: Sender<Message>) {
    thread::spawn(move || {
        let _ = match git.load_repository_state() {
            Ok(st) => sender.send(Message::RepositoryFetched(st)),
            Err(e) => sender.send(Message::GitFailed(e)),
        };
    });
}

/// Git fetchの実行
pub fn exec_fetch(git: GitService, sender: Sender<Message>, remote: String) {
    thread::spawn(move || {
        let log_msg = format!("Fetched update from '{}'", &remote);
        let _ = match git.fetch(&remote) {
            Ok(st) => sender.send(Message::GitFinished(st, log_msg)),
            Err(e) => sender.send(Message::GitFailed(e)),
        };
    });
}

/// コミット詳細の取得
pub fn exec_get_commit_hunk(git: GitService, sender: Sender<Message>, hash: impl Into<String>) {
    let hash = hash.into();
    thread::spawn(move || match git.load_commit_detail(&hash) {
        Ok(cd) => {
            let _ = sender.send(Message::CommitDetailFetched(cd));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

/// Worktreeのdiffを取得する
pub fn exec_get_file_diff(git: GitService, sender: Sender<Message>) {
    thread::spawn(move || {
        let _ = match git.load_file_diff() {
            Ok(df) => sender.send(Message::FileDiffFetched(df)),
            Err(e) => sender.send(Message::GitFailed(e)),
        };
    });
}

/// indexのdiffを取得する
pub fn exec_get_staged_file_diff(git: GitService, sender: Sender<Message>) {
    thread::spawn(move || {
        let _ = match git.load_staged_file_diff() {
            Ok(df) => sender.send(Message::StagedFileDiffFetched(df)),
            Err(e) => sender.send(Message::GitFailed(e)),
        };
    });
}

pub fn exec_toggle_hunk_stage(
    git: GitService,
    sender: Sender<Message>,
    file_name: &str,
    patch: impl Into<String>,
    reverse: bool,
) {
    let patch = patch.into();
    let log_msg = if reverse {
        format!("Unstaged hunk in '{}'", file_name)
    } else {
        format!("Staged hunk in '{}'", file_name)
    };
    thread::spawn(move || match git.toggle_stage_hunk(&patch, reverse) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

/// hunkごとのdicardを実行
pub fn exec_discard_hunk(
    git: GitService,
    sender: Sender<Message>,
    file_name: String,
    patch: String,
) {
    let log_msg = format!("Dicard hunk in '{}'", file_name);
    thread::spawn(move || match git.discard_hunk(&patch) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

/// fileごとのdicardを実行
pub fn exec_discard_file(git: GitService, sender: Sender<Message>, file: String) {
    let log_msg = format!("Dicard changes in '{}'", &file);
    thread::spawn(move || match git.discard_file(&file) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

pub fn exec_stage_file(git: GitService, sender: Sender<Message>, file: impl Into<String>) {
    let file = file.into();
    let log_msg = format!("Staged {}", &file);
    thread::spawn(move || match git.stage_file(&file) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

pub fn exec_unstage_file(git: GitService, sender: Sender<Message>, file: impl Into<String>) {
    let file = file.into();
    let log_msg = format!("Unstaged {}", &file);
    thread::spawn(move || match git.unstage_file(&file) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

pub fn exec_commit(git: GitService, sender: Sender<Message>, message: impl Into<String>) {
    let message = message.into();
    let log_msg = "Create commit".to_string();
    thread::spawn(move || match git.commit(&message) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

pub fn exec_load_log_by_branch(
    git: GitService,
    sender: Sender<Message>,
    branch: impl Into<String>,
) {
    let branch = branch.into();
    thread::spawn(move || match git.load_log_by_branch(&branch) {
        Ok(commits) => {
            let _ = sender.send(Message::CommitLogFetched(commits));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

pub fn exec_switch_branch(git: GitService, sender: Sender<Message>, branch: impl Into<String>) {
    let branch = branch.into();
    let log_msg = format!("Switched to branch '{}'", &branch);
    thread::spawn(move || match git.switch_branch(&branch) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

/// ブランチの削除実行
pub fn exec_delete_branch(
    git: GitService,
    sender: Sender<Message>,
    branch: impl Into<String>,
    force: bool,
) {
    let branch = branch.into();
    let log_msg = format!("Deleted branch '{}'", &branch);
    thread::spawn(move || match git.delete_branch(&branch, force) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

/// ブランチ作成実行
pub fn exec_create_branch(git: GitService, sender: Sender<Message>, branch: impl Into<String>) {
    let branch = branch.into();
    let log_msg = format!("Created branch '{}'", &branch);
    thread::spawn(move || match git.create_branch(&branch) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

/// ブランチのマージ実行
pub fn exec_merge_branch(
    git: GitService,
    sender: Sender<Message>,
    branch: impl Into<String>,
    option: MergeOption,
) {
    let branch = branch.into();
    let log_msg = format!("Merged branch '{}'", &branch);
    thread::spawn(move || match git.merge_branch(&branch, option) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

/// リベース実行
pub fn exec_rebase(git: GitService, sender: Sender<Message>, branch: impl Into<String>) {
    let branch = branch.into();
    let log_msg = format!("Rebsed onto '{}'", &branch);
    thread::spawn(move || match git.rebase(&branch) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

/// リモートへのプッシュを実行
pub fn exec_push(
    git: GitService,
    sender: Sender<Message>,
    remote: impl Into<String>,
    branch_name: impl Into<String>,
    has_upstream: bool,
) {
    let remote = remote.into();
    let branch = branch_name.into();
    let log_msg = if has_upstream {
        "Pushed to upstream".to_string()
    } else {
        format!("Pushed to '{}/{}'", &remote, &branch)
    };
    thread::spawn(move || match git.push(&remote, &branch, has_upstream) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

/// プルの実行
pub fn exec_pull(git: GitService, sender: Sender<Message>, remote_branch: Option<String>) {
    let log_msg = "Pulled changes from remote branch".to_string();
    thread::spawn(move || match git.pull(remote_branch.as_deref()) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

/// upstreamの有無の確認を実行する
pub fn exec_check_upstream(git: GitService, sender: Sender<Message>, operation: Operation) {
    thread::spawn(move || match git.has_upstream() {
        Ok(res) => {
            let _ = sender.send(Message::ConfirmUpstream {
                has_upstream: res.is_some(),
                operation,
            });
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

pub fn exec_reset_commit(
    git: GitService,
    sender: Sender<Message>,
    target_commit_hash: String,
    mode: ResetMode,
) {
    let mode_str = match mode {
        ResetMode::Mixed => "--mixed",
        ResetMode::Soft => "--soft",
        ResetMode::Hard => "--hard",
    };
    let log_msg = format!(
        "Reset current branch to '{}' using {}",
        &target_commit_hash, mode_str
    );
    thread::spawn(move || match git.reset_commit(&target_commit_hash, mode) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

pub fn exec_revert_commit(
    git: GitService,
    sender: Sender<Message>,
    target: String,
    mainline: Option<usize>,
) {
    let log_msg = format!("Reverted '{}'", target);
    thread::spawn(move || match git.revert_commit(&target, mainline) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

pub fn exec_amend_commit(git: GitService, sender: Sender<Message>, message: String) {
    let log_msg = "edit commit message".to_string();
    thread::spawn(move || match git.amend_commit(&message) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

pub fn exec_interactive_rebase(
    git: GitService,
    sender: Sender<Message>,
    todo_path: PathBuf,
    reword_path: PathBuf,
    base_point: String,
    log_message: String,
) {
    thread::spawn(
        move || match git.interactive_rebase(&todo_path, &reword_path, &base_point) {
            Ok(state) => {
                let _ = sender.send(Message::GitFinished(state, log_message));
            }
            Err(e) => {
                let _ = sender.send(Message::GitFailed(e));
            }
        },
    );
}

/// Stash Patchの読み込み
pub fn exec_load_stash_patch(git: GitService, sender: Sender<Message>, stash_ref: String) {
    thread::spawn(move || match git.load_stash_patch(&stash_ref) {
        Ok(result) => {
            let _ = sender.send(Message::StashPatchFetched(result));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

// Stash saveの実行
pub fn exec_stash_save(git: GitService, sender: Sender<Message>, message: Option<String>) {
    let log_msg = "Changes saved to stash".to_string();
    thread::spawn(move || match git.stash_save(message.as_deref()) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

/// Stash applyの実行
pub fn exec_stash_apply(git: GitService, sender: Sender<Message>, stash_ref: String) {
    let log_msg = format!("Apply {}", stash_ref);
    thread::spawn(move || match git.stash_apply(&stash_ref) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}
/// Stash popの実行
pub fn exec_stash_pop(git: GitService, sender: Sender<Message>, stash_ref: String) {
    let log_msg = format!("Pop {}", stash_ref);
    thread::spawn(move || match git.stash_pop(&stash_ref) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}
/// Stash dropの実行
pub fn exec_stash_drop(git: GitService, sender: Sender<Message>, stash_ref: String) {
    let log_msg = format!("Drop {}", stash_ref);
    thread::spawn(move || match git.stash_drop(&stash_ref) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

pub fn exec_cherry_pick(git: GitService, sender: Sender<Message>, hash: String, branch_name: &str) {
    let log_msg = format!("Cherry-picked {} onto {}", &hash, branch_name);
    thread::spawn(move || match git.cherry_pick(&hash) {
        Ok(state) => {
            let _ = sender.send(Message::GitFinished(state, log_msg));
        }
        Err(e) => {
            let _ = sender.send(Message::GitFailed(e));
        }
    });
}

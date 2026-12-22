//! アプリケーションから外部のコマンドを実行するためのモジュール

use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

use color_eyre::eyre::{Ok, OptionExt, Result, bail};

use crate::git::model::{MergeOption, ResetMode};

// NOTE
// このコマンドはgitコマンドしか使わないのでgit用に抽象化を検討する

/// コマンド実行用の抽象関数
fn execute_output(path: &Path, command: &str, args: &[&str]) -> Result<Output> {
    // TODO: 環境変数を設定
    let output = Command::new(command)
        .current_dir(path)
        .args(args)
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("{}", stderr.trim());
    }

    Ok(output)
}

/// String戻り値とするコマンド実行関数
fn execute_string(path: &Path, command: &str, args: &[&str]) -> Result<String> {
    let output = execute_output(path, command, args)?;
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

/// パッチとして扱う出力をそのまま文字列で返す。
///
/// unified diffでは先頭が空白だけの行もhunkの文脈行として意味を持つため、
/// `trim` してはならない。
fn execute_raw_string(path: &Path, command: &str, args: &[&str]) -> Result<String> {
    let output = execute_output(path, command, args)?;
    Ok(String::from_utf8(output.stdout)?)
}

fn git_output(path: &Path, args: &[&str]) -> Result<Output> {
    execute_output(path, "git", args)
}

fn git_string(path: &Path, args: &[&str]) -> Result<String> {
    execute_string(path, "git", args)
}

fn git_raw_string(path: &Path, args: &[&str]) -> Result<String> {
    execute_raw_string(path, "git", args)
}

/// Status取得
pub fn status(path: &Path) -> Result<String> {
    git_raw_string(
        path,
        &["status", "--untracked-files=all", "--porcelain=v2", "-z"],
    )
}

/// Log取得
///
/// ## args:
/// 特定のブランチについてLogを取得したい場合: Some(branch)
/// 現在のブランチについてLogを取得したい場合: None
pub fn log(path: &Path, branch: Option<&str>) -> Result<String> {
    let args = match branch {
        Some(branch) => vec!["log", "--pretty=format:%H|%P|%an|%as|%s", branch],
        None => vec!["log", "--pretty=format:%H|%P|%an|%as|%s"],
    };
    git_string(path, &args)
}

/// Branch取得
pub fn get_branch(repo_path: &Path) -> Result<String> {
    let args = &[
        "for-each-ref",
        "--format=%(refname)%00%(refname:short)%00%(objectname)%00%(symref)%00%(HEAD)",
        "refs/heads/",
        "refs/remotes/",
    ];
    git_raw_string(repo_path, args)
}

/// fetchの実行
pub fn fetch(path: &Path, remote: &str) -> Result<Output> {
    git_output(path, &["fetch", remote])
}

/// Gitのrootを取得
/// この関数はgit root dirが不明なためpathを指定しない
pub fn root_path() -> Result<PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()?;

    // Gitリポジトリでない場合はエラー表示
    if !output.status.success() {
        bail!("Not inside a Git repository");
    }

    Ok(PathBuf::from(String::from_utf8(output.stdout)?.trim()))
}

/// stash listを取得
pub fn stash_list(path: &Path) -> Result<String> {
    git_string(path, &["stash", "list", "--format=%gd|%H|%as|%an|%gs"])
}

/// HEADを取得
pub fn get_head(path: &Path) -> Result<String> {
    git_string(path, &["rev-parse", "HEAD"])
}

/// Git pull コマンド
pub fn pull(path: &Path, remote_brench: Option<&str>) -> Result<Output> {
    if let Some(branch) = remote_brench {
        let chunk: Vec<&str> = branch.split('/').collect();
        if chunk.len() < 2 {
            bail!("failed to parse remote branch");
        }
        git_output(path, &["pull", chunk[0], chunk[1]])
    } else {
        git_output(path, &["pull"])
    }
}

/// UpStreamの確認をするコマンド
pub fn check_upstream(path: &Path) -> Result<Output> {
    let args = &[
        "rev-parse",
        "--abbrev-ref",
        "--symbolic-full-name",
        "@{upstream}",
    ];
    let output = Command::new("git").args(args).current_dir(path).output()?;
    Ok(output)
}

/// Git Showを実行し各コミットのHunkを取得
pub fn show_commit(path: &Path, commit_hash: &str) -> Result<String> {
    git_string(
        path,
        &[
            "show",
            "--no-color",
            "--numstat",
            "-p",
            "--format=format:'%nCommit:%H%nAuthor:%an%nEmail:%ae%nDate:%ad%nSubject:%s%nMessage-body:%n%b'",
            commit_hash,
        ],
    )
}

pub fn show_diff(path: &Path) -> Result<String> {
    git_raw_string(path, &["diff", "--no-color"])
}

pub fn show_staged_diff(path: &Path) -> Result<String> {
    git_raw_string(path, &["diff", "--no-color", "--cached"])
}

/// 未追跡ファイルを空ファイルとの差分として取得する。
/// `git diff --no-index` は差分がある場合に終了コード 1 を返す。
pub fn show_untracked_diff(path: &Path, file: &str) -> Result<String> {
    let output = Command::new("git")
        .current_dir(path)
        .args([
            "diff",
            "--no-index",
            "--no-color",
            "--",
            null_device(),
            file,
        ])
        .output()?;

    if !output.status.success() && output.status.code() != Some(1) {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("{}", stderr.trim());
    }

    Ok(String::from_utf8(output.stdout)?)
}

#[cfg(windows)]
fn null_device() -> &'static str {
    "NUL"
}

#[cfg(not(windows))]
fn null_device() -> &'static str {
    "/dev/null"
}

pub fn apply_cached_patch(path: &Path, patch: &str, reverse: bool) -> Result<Output> {
    let args = if reverse {
        vec!["apply", "--cached", "--reverse"]
    } else {
        vec!["apply", "--cached"]
    };
    let mut child = Command::new("git")
        .args(args)
        .current_dir(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .as_mut()
        .ok_or_eyre("failed to open git stdin")?
        .write_all(patch.as_bytes())?;
    let output = child.wait_with_output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("{}", stderr.trim());
    }
    Ok(output)
}

/// Discard用のパッチを当てるためのコマンド
pub fn apply_discard_patch(path: &Path, patch: &str) -> Result<Output> {
    let args = &["apply", "-R"];
    let mut child = Command::new("git")
        .args(args)
        .current_dir(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .as_mut()
        .ok_or_eyre("failed to open git stdin")?
        .write_all(patch.as_bytes())?;
    let output = child.wait_with_output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("{}", stderr.trim());
    }
    Ok(output)
}

/// ファイルのworktreeからのリストア
pub fn restore_worktree(path: &Path, file: &str) -> Result<Output> {
    git_output(path, &["restore", "--worktree", file])
}

/// ファイルのindexへのadd
pub fn add_file(path: &Path, file: &str) -> Result<Output> {
    git_output(path, &["add", file])
}

/// ファイルのリストア
pub fn restore_stage(path: &Path, file: &str) -> Result<Output> {
    git_output(path, &["restore", "--staged", file])
}

/// コミットを実行
pub fn commit(path: &Path, message: &str) -> Result<Output> {
    git_output(path, &["commit", "-m", message])
}

/// ブランチ名を指定してコミットログを取得する
pub fn log_by_branch(path: &Path, branch: &str) -> Result<Output> {
    git_output(path, &["log", branch, "--pretty=format:%H|%P|%an|%as|%s"])
}

/// ブランチ切り替え
pub fn switch_branch(path: &Path, branch: &str) -> Result<Output> {
    git_output(path, &["checkout", branch])
}

/// リモート取得
pub fn get_remote(path: &Path) -> Result<String> {
    git_string(path, &["remote"])
}

fn delete_branch_args(branch: &str, force: bool) -> [&str; 3] {
    if force {
        ["branch", "-D", branch]
    } else {
        ["branch", "-d", branch]
    }
}

/// ブランチ削除
pub fn delete_branch(path: &Path, branch: &str, force: bool) -> Result<Output> {
    let args = delete_branch_args(branch, force);
    git_output(path, &args)
}

/// ブランチのマージ
pub fn marge_branch(path: &Path, branch: &str, option: MergeOption) -> Result<Output> {
    let args = match option {
        MergeOption::Default => &["merge", "--ff", branch],
        MergeOption::NoFf => &["merge", "--no-ff", branch],
        MergeOption::Squash => &["merge", "--squash", branch],
    };
    git_output(path, args)
}

/// リベース
pub fn rebase(path: &Path, branch: &str) -> Result<Output> {
    let args = &["rebase", branch];
    git_output(path, args)
}

/// Cherry Pick
pub fn cherry_pick(path: &Path, hash: &str) -> Result<Output> {
    git_output(path, &["cherry-pick", hash])
}

/// ブランチ作成
pub fn create_branch(path: &Path, branch: &str) -> Result<Output> {
    let args = &["checkout", "-b", branch];
    git_output(path, args)
}

/// プッシュ
pub fn push_branch(path: &Path, remote: &str, branch: &str, has_upstream: bool) -> Result<Output> {
    let args = if has_upstream {
        &vec!["push"]
    } else {
        &vec!["push", "-u", remote, branch]
    };
    git_output(path, args)
}

/// git/MERGE_HEADのパスを取得
pub fn resolve_git_path(repo_path: &Path, path: &str) -> Result<PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--git-path", path])
        .current_dir(repo_path)
        .output()?;

    if !output.status.success() {
        bail!("git rev-parse --git-path {} failed", path);
    }

    let path = String::from_utf8(output.stdout)?.trim_end().to_owned();

    Ok(PathBuf::from(path))
}

/// コミットのリセット
pub fn reset(repo_path: &Path, target_commit_hash: &str, mode: ResetMode) -> Result<Output> {
    let args = match mode {
        ResetMode::Mixed => &["reset", "--mixed", target_commit_hash],
        ResetMode::Soft => &["reset", "--soft", target_commit_hash],
        ResetMode::Hard => &["reset", "--hard", target_commit_hash],
    };
    git_output(repo_path, args)
}

/// コミットをrevertする。mainlineはマージコミットの親番号（1始まり）。
pub fn revert(
    repo_path: &Path,
    target_commit_hash: &str,
    mainline: Option<usize>,
) -> Result<Output> {
    match mainline {
        Some(parent) => git_output(
            repo_path,
            &["revert", "-m", &parent.to_string(), target_commit_hash],
        ),
        None => git_output(repo_path, &["revert", target_commit_hash]),
    }
}

/// コミットメッセージを編集する
pub fn amend(repo_path: &Path, message: &str) -> Result<Output> {
    let args = &["commit", "--amend", "-m", message];
    git_output(repo_path, args)
}

/// git rebase -i コマンド
pub fn interactive_rebase(
    repo_path: &Path,
    todo_path: &Path,
    reword_path: &Path,
    base_point: &str,
) -> Result<Output> {
    let git_editor =
        dotenvy::var("NEATGIT_GIT_EDITOR").unwrap_or("neatgit edit-helper".to_string());
    let target = format!("{}^", base_point);
    let args = &["rebase", "-i", &target];
    let output = Command::new("git")
        .current_dir(repo_path)
        .env(
            "GIT_SEQUENCE_EDITOR",
            format!("{} {}", git_editor, todo_path.to_string_lossy()),
        )
        .env(
            "GIT_EDITOR",
            format!("{} {}", git_editor, reword_path.to_string_lossy()),
        )
        .args(args)
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("{}", stderr.trim());
    }

    Ok(output)
}

/// 第一親経路のマージコミットを取得
pub fn get_first_parent_marge_commit(repo_path: &Path, base_point: &str) -> Result<Output> {
    let range = format!("{}^..HEAD", base_point);
    let check = git_output(
        repo_path,
        &["rev-list", "--first-parent", "--merges", &range],
    )?;
    if !check.status.success() {
        bail!("failed get merge commit for prepare combine commit");
    }
    Ok(check)
}

/// スタッシュのパッチを表示
pub fn show_stash_patch(repo_path: &Path, stash_ref: &str) -> Result<String> {
    let args = &["stash", "show", "--patch", stash_ref];
    git_raw_string(repo_path, args)
}

/// スタッシュセーブ
pub fn stash_save(repo_path: &Path, message: Option<&str>) -> Result<Output> {
    let args: Vec<&str>;
    if let Some(msg) = message {
        args = vec!["stash", "save", "-m", msg];
    } else {
        args = vec!["stash", "save"];
    }
    git_output(repo_path, &args)
}

pub fn stash_apply(repo_path: &Path, stash_ref: &str) -> Result<Output> {
    let args = &["stash", "apply", stash_ref];
    git_output(repo_path, args)
}

pub fn stash_pop(repo_path: &Path, stash_ref: &str) -> Result<Output> {
    let args = &["stash", "pop", stash_ref];
    git_output(repo_path, args)
}

pub fn stash_drop(repo_path: &Path, stash_ref: &str) -> Result<Output> {
    let args = &["stash", "drop", stash_ref];
    git_output(repo_path, args)
}

/// バージョン出力用のコマンド
pub fn version(repo_path: &Path) -> Result<String> {
    let args = &["--version"];
    git_string(repo_path, args)
}

/// 外部コマンドの実行
pub fn execute_git_command(command: &str) -> Result<()> {
    let args = shell_words::split(command)?;

    let (program, args) = args.split_first().ok_or_eyre("Empty command")?;

    if program != "git" {
        bail!("Only Git commands are allowed");
    }

    Command::new("git").args(args).spawn()?.wait()?;

    Ok(())
}

pub fn get_local_tags(repo_path: &Path) -> Result<String> {
    let args = &[
        "for-each-ref",
        "--format=%(refname:short)%00%(objectname)%00%(objecttype)",
        "refs/tags",
    ];
    git_raw_string(repo_path, args)
}

pub fn get_annotations(repo_path: &Path, oids: &[&str]) -> Result<Output> {
    let mut child = Command::new("git")
        .current_dir(repo_path)
        .arg("cat-file")
        .args(["--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().ok_or_eyre("failed to get stdin")?;

    let input = oids.join("\n") + "\n";
    stdin.write_all(input.as_bytes())?;
    drop(stdin);
    let output = child.wait_with_output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("{}", stderr.trim());
    }

    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_delete_branch_args() {
        assert_eq!(
            delete_branch_args("feature/hoge", false),
            ["branch", "-d", "feature/hoge"]
        );
        assert_eq!(
            delete_branch_args("feature/hoge", true),
            ["branch", "-D", "feature/hoge"]
        );
    }
}

//! Gitリポジトリの操作が作業途中か調査するモジュール
use std::path::Path;

use crate::git::{command, model::OperationState};
use color_eyre::eyre::{Ok, Result};

/// マージの途中なのかを判定
fn is_merging(repo_path: &Path) -> Result<bool> {
    let path = command::resolve_git_path(repo_path, "MERGE_HEAD")?;
    Ok(path.exists())
}

/// Cherry-Pickの途中なのかを判定
fn is_cherry_picking(repo_path: &Path) -> Result<bool> {
    let merge_apply = command::resolve_git_path(repo_path, "rebase-apply")?;
    let merge_head = command::resolve_git_path(repo_path, "rebase-head")?;
    Ok((merge_apply.exists() && merge_apply.is_dir())
        || (merge_head.exists() && merge_head.is_dir()))
}

/// rebaseの途中なのかを判定
fn is_rebaseing(repo_path: &Path) -> Result<bool> {
    let path = command::resolve_git_path(repo_path, "CHERRY_PICK_HEAD")?;
    Ok(path.exists())
}

/// 作業途中のオペレーションがあるか判定しステータスを返す
pub fn detect_operation_state(repo_path: &Path) -> Result<OperationState> {
    if is_merging(repo_path)? {
        Ok(OperationState::Merge)
    } else if is_rebaseing(repo_path)? {
        Ok(OperationState::Rebase)
    } else if is_cherry_picking(repo_path)? {
        Ok(OperationState::CherryPick)
    } else {
        Ok(OperationState::None)
    }
}

//! ファイルの処理を行なうモジュール

use std::{
    fs,
    path::{Path, PathBuf},
};

use color_eyre::eyre::{Ok, Result};

use crate::{git::model::Commit, ui::model::CombineMode};

/// todoファイルを作成して一時保存する
pub fn create_reword_todo_file(
    commits: &[Commit],
    target: &str,
    save_dir: &Path,
) -> Result<PathBuf> {
    // 文字列の作成
    fn reword_str(hash: &str, target: &str) -> String {
        let word = if hash == target { "reword" } else { "pick" };
        format!("{} {}", word, hash)
    }
    let contents = commits
        .iter()
        .rev()
        .map(|commit| reword_str(&commit.hash, target))
        .collect::<Vec<String>>()
        .join("\n");

    // ファイルの保存
    if !save_dir.exists() {
        fs::create_dir_all(save_dir)?;
    }
    let path = save_dir.join(format!("todo_{}.txt", uuid::Uuid::new_v4()));
    fs::write(&path, contents)?;
    Ok(path)
}

/// コミットメッセージ保存用のeditファイルを作成して一時保存する
pub fn create_reword_file(message: &str, save_dir: &Path) -> Result<PathBuf> {
    if !save_dir.exists() {
        fs::create_dir_all(save_dir)?;
    }
    let path = save_dir.join(format!("edit_{}.txt", uuid::Uuid::new_v4()));
    fs::write(&path, message)?;
    Ok(path)
}

pub fn create_combine_todo(
    commits: &[Commit],
    from: usize,
    to: usize,
    mode: CombineMode,
    save_dir: &Path,
) -> Result<PathBuf> {
    fn create_line(hash: &str, index: usize, to: usize, from: usize, mode: CombineMode) -> String {
        let word = if index >= from && index < to {
            match mode {
                CombineMode::Fixup => "fixup".to_string(),
                CombineMode::Squash => "squash".to_string(),
            }
        } else {
            String::from("pick")
        };

        format!("{} {}", word, hash)
    }

    let contents = commits
        .iter()
        .enumerate()
        .map(|(index, commit)| create_line(&commit.hash, index, to, from, mode))
        .rev()
        .collect::<Vec<String>>()
        .join("\n");

    // ファイルの保存
    if !save_dir.exists() {
        fs::create_dir_all(save_dir)?;
    }
    let path = save_dir.join(format!("combine_{}.txt", uuid::Uuid::new_v4()));
    fs::write(&path, contents)?;
    Ok(path)
}

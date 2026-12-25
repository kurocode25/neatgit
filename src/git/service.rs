//! Git処理のサービスを提供する
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Output,
};

use color_eyre::eyre::{Ok, Result};

use crate::git::{
    command, detect,
    model::{
        AnnotationTag, Commit, CommitDetail, DiffFile, LocalTag, MergeOption, RepositoryState,
        ResetMode, TagType,
    },
    parser::{self, parse_branch, parse_diff, parse_file, parse_log, parse_patch, parse_stash},
};

/// GitServiceの責務は
#[derive(Debug, Clone)]
pub struct GitService {
    pub root_path: PathBuf,
}

impl GitService {
    /// GitServiceの初期化処理
    pub fn init(path: PathBuf) -> Self {
        GitService { root_path: path }
    }

    /// RepositoryStateの取得
    pub fn load_repository_state(&self) -> Result<RepositorySnapshot> {
        let repo_state = RepositoryState {
            root_path: self.root_path.clone(),
            branches: parse_branch(command::get_branch(&self.root_path)?),
            commits: parse_log(command::log(&self.root_path, None)?),
            remotes: command::get_remote(&self.root_path)?
                .lines()
                .map(str::to_owned)
                .collect(),
            tags: get_tags(&self.root_path)?,
            files: parse_file(command::status(&self.root_path)?),
            head: command::get_head(&self.root_path)?,
            stashes: parse_stash(command::stash_list(&self.root_path)?),
            operation_state: detect::detect_operation_state(&self.root_path)?,
        };
        let staged_files = self.load_staged_file_diff()?;
        let unstaged_files = self.load_file_diff()?;
        Ok(RepositorySnapshot {
            repo_state,
            staged_files,
            unstaged_files,
        })
    }

    /// コミット詳細のHunkを読み込み
    pub fn load_commit_detail(&self, hash: &str) -> Result<CommitDetail> {
        parse_diff(&command::show_commit(&self.root_path, hash)?)
    }

    /// worktreeのdiffを取得
    pub fn load_file_diff(&self) -> Result<Vec<DiffFile>> {
        let mut files = parse_patch(&command::show_diff(&self.root_path)?)?;
        let untracked = parse_file(command::status(&self.root_path)?);

        for file in untracked.into_iter().filter(|file| {
            file.index_status == crate::git::model::FileStatus::Untracked
                && file.worktree_status == crate::git::model::FileStatus::Untracked
        }) {
            let path = file.path.to_string_lossy();
            files.extend(parse_patch(&command::show_untracked_diff(
                &self.root_path,
                path.as_ref(),
            )?)?);
        }

        Ok(files)
    }

    /// indexのdiffを取得
    pub fn load_staged_file_diff(&self) -> Result<Vec<DiffFile>> {
        parse_patch(&command::show_staged_diff(&self.root_path)?)
    }

    // Gitで使える機能は以下に追加する

    /// pullコマンドを実行しGitの状態を返す
    pub fn pull(&self, remote_branch: Option<&str>) -> Result<ServiceResult> {
        let output = command::pull(&self.root_path, remote_branch)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// UpStreamを持つか判定
    pub fn has_upstream(&self) -> Result<Option<String>> {
        let output = command::check_upstream(&self.root_path)?;
        Ok(if output.status.success() {
            let upstream = String::from_utf8_lossy(&output.stdout).to_string();
            Some(upstream)
        } else {
            None
        })
    }

    // fetch
    pub fn fetch(&self, remote: &str) -> Result<ServiceResult> {
        Ok(ServiceResult {
            snapshot: self.load_repository_state()?,
            output: command::fetch(&self.root_path, remote)?,
        })
    }
    // commit
    // merge

    pub fn toggle_stage_hunk(&self, patch: &str, reverse: bool) -> Result<ServiceResult> {
        let output = command::apply_cached_patch(&self.root_path, patch, reverse)?;
        let snapshot = self.load_repository_state()?;

        Ok(ServiceResult { snapshot, output })
    }

    /// ファイル単位でステージングする
    pub fn stage_file(&self, file: &str) -> Result<ServiceResult> {
        let output = command::add_file(&self.root_path, file)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// ファイル単位でアンステージングする
    pub fn unstage_file(&self, file: &str) -> Result<ServiceResult> {
        let output = command::restore_stage(&self.root_path, file)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// コミット実行し新ステータスを読み込む
    pub fn commit(&self, message: &str) -> Result<ServiceResult> {
        let output = command::commit(&self.root_path, message)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    pub fn load_log_by_branch(&self, branch: &str) -> Result<Vec<Commit>> {
        Ok(parse_log(command::log(&self.root_path, Some(branch))?))
    }

    pub fn switch_branch(&self, branch: &str) -> Result<ServiceResult> {
        let output = command::switch_branch(&self.root_path, branch)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// ブランチの削除
    pub fn delete_branch(&self, branch: &str, force: bool) -> Result<ServiceResult> {
        let output = command::delete_branch(&self.root_path, branch, force)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// ブランチの作成
    pub fn create_branch(&self, branch: &str) -> Result<ServiceResult> {
        let output = command::create_branch(&self.root_path, branch)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// ブランチのマージ
    pub fn merge_branch(&self, branch: &str, option: MergeOption) -> Result<ServiceResult> {
        let output = command::marge_branch(&self.root_path, branch, option)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// リベース
    pub fn rebase(&self, branch: &str) -> Result<ServiceResult> {
        let output = command::rebase(&self.root_path, branch)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// push
    pub fn push(&self, remote: &str, branch: &str, has_upstream: bool) -> Result<ServiceResult> {
        let output = command::push_branch(&self.root_path, remote, branch, has_upstream)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// hunkのworktreeへの変更を破棄する
    pub fn discard_hunk(&self, patch: &str) -> Result<ServiceResult> {
        let output = command::apply_discard_patch(&self.root_path, patch)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// ファイル単位でworktreeの変更を破棄する
    pub fn discard_file(&self, file: &str) -> Result<ServiceResult> {
        let output = command::restore_worktree(&self.root_path, file)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// 指定したコミットまでリセットする
    pub fn reset_commit(&self, target_commit_hash: &str, mode: ResetMode) -> Result<ServiceResult> {
        let output = command::reset(&self.root_path, target_commit_hash, mode)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// 指定したコミットをrevertする
    pub fn revert_commit(
        &self,
        target_commit_hash: &str,
        mainline: Option<usize>,
    ) -> Result<ServiceResult> {
        let output = command::revert(&self.root_path, target_commit_hash, mainline)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// コミットメッセージを編集する
    pub fn amend_commit(&self, message: &str) -> Result<ServiceResult> {
        let output = command::amend(&self.root_path, message)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    pub fn interactive_rebase(
        &self,
        todo_path: &Path,
        reword_path: &Path,
        base_point: &str,
    ) -> Result<ServiceResult> {
        let output =
            command::interactive_rebase(&self.root_path, todo_path, reword_path, base_point)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// stash_refを指定してpatchを取得
    pub fn load_stash_patch(&self, stash_ref: &str) -> Result<Vec<DiffFile>> {
        parse_patch(&command::show_stash_patch(&self.root_path, stash_ref)?)
    }

    /// stash save機能を提供するサービス
    pub fn stash_save(&self, message: Option<&str>) -> Result<ServiceResult> {
        let output = command::stash_save(&self.root_path, message)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// stash apply機能を提供するサービス
    pub fn stash_apply(&self, stash_ref: &str) -> Result<ServiceResult> {
        let output = command::stash_apply(&self.root_path, stash_ref)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// stash pop機能を提供するサービス
    pub fn stash_pop(&self, stash_ref: &str) -> Result<ServiceResult> {
        let output = command::stash_pop(&self.root_path, stash_ref)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// stash drop機能を提供するサービス
    pub fn stash_drop(&self, stash_ref: &str) -> Result<ServiceResult> {
        let output = command::stash_drop(&self.root_path, stash_ref)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }

    /// cherry pick機能を提供する
    pub fn cherry_pick(&self, hash: &str) -> Result<ServiceResult> {
        let output = command::cherry_pick(&self.root_path, hash)?;
        let snapshot = self.load_repository_state()?;
        Ok(ServiceResult { snapshot, output })
    }
}

fn get_tags(root_path: &Path) -> Result<Vec<LocalTag>> {
    let tags = parser::parse_local_tags(&command::get_local_tags(root_path)?)?;
    let oids: Vec<&str> = tags
        .iter()
        .filter(|tag| tag.tag_type == TagType::Annotated)
        .map(|tag| &tag.target as &str)
        .collect();
    let annotations =
        parser::parse_annotation_tag(&command::get_annotations(root_path, &oids)?.stdout)?;
    let mut map: HashMap<String, AnnotationTag> = annotations
        .into_iter()
        .map(|an| (an.oid.clone(), an))
        .collect();
    Ok(tags
        .into_iter()
        .map(|mut tag| {
            tag.annotation = map.remove(&tag.target);
            tag
        })
        .collect::<Vec<LocalTag>>())
}

#[derive(Debug)]
pub struct ServiceResult {
    pub snapshot: RepositorySnapshot,
    pub output: Output,
}

#[derive(Debug)]
pub struct RepositorySnapshot {
    pub repo_state: RepositoryState,
    pub staged_files: Vec<DiffFile>,
    pub unstaged_files: Vec<DiffFile>,
}
// Git root pathの取得
pub fn get_root_path() -> Result<PathBuf> {
    command::root_path()
}

//! Messageを受けてAppStateの更新とGitServiceを介したGitコマンドの実行を行なうモジュール

// NOTE:
// update() currently performs both state updates and starts asynchronous Git
// operations. If this function grows significantly or side effects become
// difficult to manage, consider separating command dispatch into a dedicated
// dispatcher.

mod branch;
mod stash;
mod tag;

use std::{fs, path::PathBuf};

use color_eyre::eyre::{Ok, OptionExt, Result, bail};
use crossterm::event::KeyEvent;
use ratatui_textarea::TextArea;

use crate::{
    app::Application,
    file,
    git::{
        command,
        model::{Commit, CommitDetail, DiffFile, FileStatus, MergeOption, ResetMode},
        patch::create_hunk_patch,
        runner,
        service::{RepositorySnapshot, ServiceResult},
    },
    message::{Message, Operation},
    ui::{
        common::{self, calc_commit_detail_row},
        dialog::help::help_line_count,
        model::{
            BranchCreateDialogState, BranchDeleteDialogState, BranchDeleteOption,
            BranchMergeDialogState, CombineCommitDialogState, CombineMode, CommandDialogState,
            CommitDialogState, ConfirmDialogState, Dialog, DiffFileView, FileScreenFocus,
            HelpDialogState, HunkMeta, Mode, OperationLogKind, PendingHunkFocus,
            PushConfirmDialogState, RepositorySummary, ResetConfirmDialogState,
            RevertConfirmDialogState, Screen, ScreenState, SelectRemoteBranchDialogState,
            SelectRemoteDialogState, tag::TagScreenMode,
        },
    },
};

const PROCESS_PENDING_MSG: &str = "Another operation is in progress.";

/// Messageを受けてAppState更新とGitコマンドの実行をする処理
pub fn update(message: Message, app: &mut Application) -> Result<bool> {
    match message {
        Message::Quit => quit(app),
        Message::Reload => reload(app),
        Message::Fetch => prepare_fetch(app),
        Message::GitFinished(state, log_msg) => finish_git(state, &log_msg, app),
        Message::GitFailed(err) => fail_git(err, app),
        Message::CloseDialog => close_dialog(app),
        Message::NavigateTo(screen) => navigate_to(screen, app),
        Message::NextScreen => next_screen(app),
        Message::PrevScreen => prev_screen(app),
        Message::OpenCommandPalette => open_command_palette(app),
        Message::OpenHelpDialog => open_help_dialog(app),
        Message::OpenBranchCreateDialog => open_branch_create_dialog(app),
        Message::OpenBranchDeleteDialog => open_branch_delete_dialog(app),
        Message::ToggleBranchDeleteOption => toggle_branch_delete_option(app),
        Message::CreateBranch(branch_name) => create_branch(app, &branch_name),
        Message::ConfirmDeleteBranch => confirm_delete_branch(app),
        Message::OpenCommitDialog(operation) => open_commit_dialog(app, operation),
        Message::OpenMergeDialog => open_merge_dialog(app),
        Message::SelectNext => select_next(app),
        Message::SelectPrev => select_prev(app),
        Message::JumpDown => jump_down(app),
        Message::JumpUp => jump_up(app),
        Message::MultiSelectNext => multi_select_next(app),
        Message::MultiSelectPrev => multi_select_prev(app),
        Message::ExitMultiSelectMode => exit_multi_select_mode(app),
        Message::CommitSelected => select_commit(app),
        Message::CommitDetailFetched(cd) => set_commit_detail(app, cd),
        Message::DetailClosed => close_detail(app),
        Message::FileDiffFetched(files) => set_file_diff(app, files),
        Message::StagedFileDiffFetched(files) => set_staged_file_diff(app, files),
        Message::FileSelected => select_file(app),
        Message::SelectionCleared => deselect_file(app),
        Message::ToggleStage => toggle_stage(app),
        Message::FocusLeft => focus_left(app),
        Message::FocusRight => focus_right(app),
        Message::UpdateTextArea(key) => update_textarea(app, key),
        Message::Commit(message) => commit(app, &message),
        Message::CommitLogFetched(commits) => set_commits(app, commits),
        Message::BranchSelected => select_branch(app),
        Message::Switch => switch_branch(app),
        Message::Merge(branch_name) => confirm_merge_branch(app, &branch_name),
        Message::RepositoryFetched(state) => fetch_repository_state(state, app),
        Message::ConfrimDialogAccepted => handle_confirm_dialog_accepted(app),
        Message::PushConfrimDialogAccepted => handle_push_confirm_dialog_accepted(app),
        Message::PrepareDiscardHunk => prepare_dicard_hunk(app),
        Message::DiscardHunkChanges { file, patch } => discard_hunk(app, file, patch),
        Message::PrepareDiscardFile => prepare_discard_file(app),
        Message::DiscardChanges { file } => discard_file(app, file),
        Message::Push {
            remote,
            branch_name,
            has_upstream,
        } => push(app, &remote, &branch_name, has_upstream),
        Message::PreparePush => prepare_push(app),
        Message::PrepareRebase => prepare_rebase(app),
        Message::Rebase(branch_name) => rebase(app, &branch_name),
        Message::Pull => prepare_pull(app),
        Message::ConfirmUpstream {
            has_upstream,
            operation,
        } => confirm_upstream(app, has_upstream, operation),
        Message::PrepareReset => prepare_reset(app),
        Message::Reset => reset(app),
        Message::PrepareRevert => prepare_revert(app),
        Message::Revert => revert(app),
        Message::Amend(message) => amend_commit(app, message),
        Message::PrepareCombine => prepare_combine(app),
        Message::Combine(mode) => combine(app, mode),
        Message::StashSelected => fetch_stash_patch(app),
        Message::StashPatchFetched(patch_data) => set_stash_patch(app, patch_data),
        Message::Tick => on_tick(app),
        Message::StashSave => stash::save(app),
        Message::PrepareStashSave => stash::prepare_stash_save(app),
        Message::PrepareStashApply => stash::prepare_ope(app, Operation::StashApply),
        Message::PrepareStashPop => stash::prepare_ope(app, Operation::StashPop),
        Message::PrepareStashDrop => stash::prepare_ope(app, Operation::StashDrop),
        Message::StashApply => stash::handle_stash_ope(app, Operation::StashApply),
        Message::StashPop => stash::handle_stash_ope(app, Operation::StashPop),
        Message::StashDrop => stash::handle_stash_ope(app, Operation::StashDrop),
        Message::CherryPick { hash } => branch::cherry_pick(app, hash),
        Message::PrepareCherryPick => branch::prepare_cherry_pick(app),
        Message::Resize(_, _) => Ok(true),
        Message::PrepareExecCommand(command) => prepare_exec_external_command(command, app),
        Message::RemoteSelected => on_remote_selected(app),
        Message::RemoteBranchSelected => on_remote_branch_selected(app),
        Message::TagSelected => tag::on_tag_selected(app),
        _ => Ok(false),
    }
}

/// アプリケーションの終了処理
fn quit(app: &mut Application) -> Result<bool> {
    if !app.app_state.ui_state.has_process() {
        app.app_state.is_quit = true;
    } else {
        app.app_state
            .ui_state
            .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
    }
    Ok(true)
}

/// 外部コマンドの実行準備
fn prepare_exec_external_command(command: String, app: &mut Application) -> Result<bool> {
    let state = &mut app.app_state.ui_state;
    if command.is_empty() {
        state.add_log("Empty command", OperationLogKind::Alert);
        return Ok(true);
    }

    state.add_log(format!("execute: '{}'", command), OperationLogKind::Normal);
    state.dialog = None;
    app.sender.send(Message::ExecCommand(command))?;
    Ok(true)
}

/// リポジトリの更新処理
fn fetch_repository_state(state: RepositorySnapshot, app: &mut Application) -> Result<bool> {
    app.app_state.ui_state.summary = RepositorySummary::from_repository(&state.repo_state);
    app.app_state.ui_state.dialog = None;
    app.app_state.ui_state.remove_active_process();
    app.app_state.repo_state = state.repo_state;
    // indexとworktreeのファイルの更新
    app.app_state.ui_state.file_screen_state.unstaged_view = state
        .unstaged_files
        .into_iter()
        .map(create_view_file)
        .collect();
    app.app_state.ui_state.file_screen_state.staged_view = state
        .staged_files
        .into_iter()
        .map(create_view_file)
        .collect();
    app.app_state
        .ui_state
        .add_log("Repository state refreshed", OperationLogKind::Normal);
    Ok(true)
}

/// Git処理の正常完了
fn finish_git(result: ServiceResult, log_msg: &str, app: &mut Application) -> Result<bool> {
    // 一時ディレクトリの片付け
    if app.app_state.temp_file_dir.exists() {
        fs::remove_dir_all(&app.app_state.temp_file_dir)?
    }

    let selected_path = app
        .app_state
        .repo_state
        .files
        .get(
            app.app_state
                .ui_state
                .file_screen_state
                .file_select
                .selected_index,
        )
        .map(|file| file.path.clone());
    let pending_hunk_focus = app
        .app_state
        .ui_state
        .file_screen_state
        .pending_hunk_focus
        .take();

    app.app_state.ui_state.summary =
        RepositorySummary::from_repository(&result.snapshot.repo_state);
    app.app_state.repo_state = result.snapshot.repo_state;
    app.app_state.ui_state.dialog = None;
    app.app_state.ui_state.remove_active_process();
    app.app_state
        .ui_state
        .add_log(log_msg, OperationLogKind::Normal);

    if app.app_state.ui_state.current_screen == Screen::File {
        let target_path = pending_hunk_focus
            .as_ref()
            .map(|pending| &pending.path)
            .or(selected_path.as_ref());
        if let Some(path) = target_path {
            if let Some(index) = app
                .app_state
                .repo_state
                .files
                .iter()
                .position(|file| file.path == *path)
            {
                app.app_state
                    .ui_state
                    .file_screen_state
                    .file_select
                    .selected_index = index;
            } else {
                // Discardなどでファイルが存在しない場合はカーソルをリセットして抜ける
                let status = &mut app.app_state.ui_state.file_screen_state;
                status.reset_cursor();
                status.focus = FileScreenFocus::Files;
                return Ok(true);
            }
        }
        app.app_state
            .ui_state
            .file_screen_state
            .file_select
            .clamp(app.app_state.repo_state.files.len());

        app.app_state.ui_state.file_screen_state.unstaged_view = result
            .snapshot
            .unstaged_files
            .into_iter()
            .map(create_view_file)
            .collect();
        app.app_state.ui_state.file_screen_state.staged_view = result
            .snapshot
            .staged_files
            .into_iter()
            .map(create_view_file)
            .collect();
        // runner::exec_get_file_diff(app.git_service.clone(), app.sender.clone());
        // runner::exec_get_staged_file_diff(app.git_service.clone(), app.sender.clone());
        if let Some(pending) = pending_hunk_focus {
            let focus = app
                .app_state
                .repo_state
                .files
                .get(
                    app.app_state
                        .ui_state
                        .file_screen_state
                        .file_select
                        .selected_index,
                )
                .map(|file| {
                    if pending.is_new_file || hunk_source_is_exhausted(file, pending.source_focus) {
                        pending.target_focus
                    } else {
                        pending.source_focus
                    }
                })
                .unwrap_or(pending.target_focus);
            set_hunk_focus_to_first_line(app, focus);
        } else if let Some(file) = app.app_state.repo_state.files.get(
            app.app_state
                .ui_state
                .file_screen_state
                .file_select
                .selected_index,
        ) {
            let focus = &mut app.app_state.ui_state.file_screen_state.focus;
            if file.worktree_status == FileStatus::Unmodified
                && *focus == FileScreenFocus::UnstagedHunks
            {
                *focus = FileScreenFocus::StagedHunks;
            } else if file.index_status == FileStatus::Unmodified
                && *focus == FileScreenFocus::StagedHunks
            {
                *focus = FileScreenFocus::UnstagedHunks;
            }
        }
    }
    Ok(true)
}

fn on_tick(app: &mut Application) -> Result<bool> {
    if app.app_state.ui_state.has_process() {
        app.app_state.ui_state.frame_next();
        Ok(true)
    } else {
        Ok(false)
    }
}

/// 選択されたスタッシュのpatchを取得する
fn fetch_stash_patch(app: &mut Application) -> Result<bool> {
    let state = &app.app_state.ui_state.stash_screen_state;
    let stashes = &app.app_state.repo_state.stashes;
    let index = state.selection.selected_index;
    let stash = stashes
        .get(index)
        .ok_or_eyre("failed to get target stash")?;
    if !app.app_state.ui_state.has_process() {
        runner::exec_load_stash_patch(
            app.git_service.clone(),
            app.sender.clone(),
            stash.id.clone(),
        );
    } else {
        show_has_process_alert(app);
    }

    Ok(true)
}

/// 取得したpatch data(DiffFile)をUIにセット
fn set_stash_patch(app: &mut Application, patch_data: Vec<DiffFile>) -> Result<bool> {
    let state = &mut app.app_state.ui_state.stash_screen_state;
    state.patch_line_count = common::calc_patch_row(&patch_data);
    state.patch_data = Some(patch_data);
    state.detail_scroll.init();
    state.mode = Mode::Detail;
    Ok(true)
}

fn next_screen(app: &mut Application) -> Result<bool> {
    let arr = [
        Screen::Log,
        Screen::File,
        Screen::Branch,
        Screen::Tag,
        Screen::Stash,
    ];

    if let Some(i) = arr
        .iter()
        .position(|screen| screen == &app.app_state.ui_state.current_screen)
    {
        let screen = arr[(i + 1) % arr.len()];
        navigate_to(screen, app)?;
    }

    Ok(true)
}

fn prev_screen(app: &mut Application) -> Result<bool> {
    let arr = [
        Screen::Log,
        Screen::File,
        Screen::Branch,
        Screen::Tag,
        Screen::Stash,
    ];

    if let Some(i) = arr
        .iter()
        .position(|screen| screen == &app.app_state.ui_state.current_screen)
    {
        let pos = i.checked_sub(1).map_or(arr.len() - 1, |n| n % arr.len());
        let screen = arr[pos];
        navigate_to(screen, app)?;
    }

    Ok(true)
}

/// コミットをまとめる処理の準備
fn prepare_combine(app: &mut Application) -> Result<bool> {
    let screen_state = &app.app_state.ui_state.log_screen_state;
    match (screen_state.select_from, screen_state.select_to) {
        (Some(f), Some(t)) => {
            // マージコミットがあるかチェック
            let from = f.min(t);
            let to = f.max(t);

            let commits = &app.app_state.repo_state.commits;
            let todo_commits = &commits[from..=to];
            let check: Vec<&Commit> = todo_commits
                .iter()
                .filter(|commit| commit.is_merge())
                .collect();

            // 経路にマージコミットを含むか
            let route_check = command::get_first_parent_marge_commit(
                &app.git_service.root_path,
                &commits[to].hash,
            )?;
            if to == from {
                // 一つしか選択されなかった場合
                let alert_msg = "Please select at least two commits to combine.";
                app.app_state
                    .ui_state
                    .add_log(alert_msg, OperationLogKind::Alert);
            } else if !check.is_empty() {
                // マージコミットを含んでいた場合
                let alert_msg = "Cannot combine commits containing merge commits.";
                app.app_state
                    .ui_state
                    .add_log(alert_msg, OperationLogKind::Alert);
            } else if !route_check.stdout.is_empty() {
                // ターゲットから最新コミットまでにマージコミットが存在した場合
                let alert_msg = "Cannot combine commits across merge commits.";
                app.app_state
                    .ui_state
                    .add_log(alert_msg, OperationLogKind::Alert);
            } else {
                let count = f.abs_diff(t) + 1;
                let state = CombineCommitDialogState::new(count);
                app.app_state.ui_state.dialog = Some(Dialog::CombineCommitDialog(state));
            }
        }
        _ => {
            bail!("failed to get selection commits range.");
        }
    }
    Ok(true)
}

/// コミットをまとめる処理
fn combine(app: &mut Application, mode: CombineMode) -> Result<bool> {
    let screen_state = &mut app.app_state.ui_state.log_screen_state;
    let commits = &app.app_state.repo_state.commits;
    let save_dir = &app.app_state.temp_file_dir;
    let mut reword_path: PathBuf = PathBuf::default();
    let mut log_message: String = "Combine commits by fixup".to_string();
    match (screen_state.select_from, screen_state.select_to) {
        (Some(f), Some(t)) => {
            let from = f.min(t);
            let to = f.max(t);
            let todo_commits = &commits[0..=to];
            // todoファイルを作成
            let todo_path = file::create_combine_todo(todo_commits, from, to, mode, save_dir)?;
            // editファイルを作成
            if let Some(Dialog::Commit { state: _, textarea }) =
                &app.app_state.ui_state.dialog.take()
            {
                let message = textarea.lines().join("\n");
                reword_path = file::create_reword_file(&message, save_dir)?;
                log_message = "Combine commits by squash".to_string();
            }
            // インタラクティブリベースを実行
            runner::exec_interactive_rebase(
                app.git_service.clone(),
                app.sender.clone(),
                todo_path,
                reword_path,
                commits[to].hash.clone(),
                log_message,
            );
            // 複数選択モード解除
            screen_state.mode = Mode::List;
            screen_state.selection.selected_index = from; // 配列の範囲外に溢れないようにする
        }
        _ => {
            bail!("failed to get selection commits range.");
        }
    }

    Ok(true)
}

/// 操作元の変更種別が消えた場合、そのペインに表示すべき Hunk は残っていない。
fn hunk_source_is_exhausted(file: &crate::git::model::GitFile, focus: FileScreenFocus) -> bool {
    match focus {
        FileScreenFocus::UnstagedHunks => file.worktree_status == FileStatus::Unmodified,
        FileScreenFocus::StagedHunks => file.index_status == FileStatus::Unmodified,
        FileScreenFocus::Files => false,
    }
}

fn set_hunk_focus_to_first_line(app: &mut Application, focus: FileScreenFocus) {
    let state = &mut app.app_state.ui_state.file_screen_state;
    state.focus = focus;
    match focus {
        FileScreenFocus::StagedHunks => state.staged_cursor = Default::default(),
        FileScreenFocus::UnstagedHunks => state.unstaged_cursor = Default::default(),
        FileScreenFocus::Files => {}
    }
}

/// Git処理の失敗
fn fail_git(err: color_eyre::eyre::Error, app: &mut Application) -> Result<bool> {
    // 一時ディレクトリの片付け
    if app.app_state.temp_file_dir.exists() {
        fs::remove_dir_all(&app.app_state.temp_file_dir)?
    }

    app.app_state.ui_state.dialog = None;
    app.app_state.ui_state.remove_active_process();
    app.app_state.ui_state.file_screen_state.pending_hunk_focus = None;
    app.app_state
        .ui_state
        .add_log(format!("Git Error: {}", err), OperationLogKind::Error);
    Ok(true)
}

/// AppStateのリロード処理
fn reload(app: &mut Application) -> Result<bool> {
    if !app.app_state.ui_state.has_process() {
        app.app_state.ui_state.active_process = Some("Reloading Git Status...".to_string());
        runner::exec_refresh_repository_state(app.git_service.clone(), app.sender.clone());

        // TODO: 各スクリーンのカーソルの位置を初期化
        let ui_state = &mut app.app_state.ui_state;
        reset_screen(&mut ui_state.log_screen_state);
        reset_screen(&mut ui_state.file_screen_state);
        reset_screen(&mut ui_state.branch_screen_state);
    } else {
        app.app_state
            .ui_state
            .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
    };
    Ok(true)
}

/// スクリーンの状態初期化
fn reset_screen(state: &mut impl ScreenState) {
    state.reset_cursor();
}

fn prepare_fetch(app: &mut Application) -> Result<bool> {
    let remotes = &app.app_state.repo_state.remotes;
    if remotes.len() > 1 {
        open_select_remote_dialog(app, Operation::Fetch)?;
    } else {
        if let Some(remote) = remotes.first() {
            return fetch(app, remote.to_string());
        }
    }
    Ok(true)
}

/// Git fetch処理
fn fetch(app: &mut Application, remote: String) -> Result<bool> {
    if !app.app_state.ui_state.has_process() {
        app.app_state.ui_state.active_process = Some("Fetching...".to_string());
        runner::exec_fetch(app.git_service.clone(), app.sender.clone(), remote);
    } else {
        show_has_process_alert(app);
    };
    Ok(true)
}

/// ダイアログを閉じる
fn close_dialog(app: &mut Application) -> Result<bool> {
    app.app_state.ui_state.dialog = None;
    Ok(true)
}

/// 左ペインにフォーカス
fn focus_left(app: &mut Application) -> Result<bool> {
    if let Screen::File = app.app_state.ui_state.current_screen {
        // 表示するHunkが存在すればフォーカスを移動する
        let state = &mut app.app_state.ui_state.file_screen_state;
        let view = state.get_selected_unstaged_view(&app.app_state.repo_state.files);
        if let Some(v) = view {
            if !v.hunks_meta.is_empty() {
                state.focus = FileScreenFocus::UnstagedHunks;
            }
        }
    }
    Ok(true)
}

/// 右ペインにフォーカス
fn focus_right(app: &mut Application) -> Result<bool> {
    if let Screen::File = app.app_state.ui_state.current_screen {
        // 表示するHunkが存在すればフォーカスを移動する
        let state = &mut app.app_state.ui_state.file_screen_state;
        let view = state.get_selected_staged_view(&app.app_state.repo_state.files);
        if let Some(v) = view {
            if !v.hunks_meta.is_empty() {
                state.focus = FileScreenFocus::StagedHunks;
            }
        }
    }
    Ok(true)
}

/// スクリーン遷移
fn navigate_to(screen: Screen, app: &mut Application) -> Result<bool> {
    if screen == Screen::File {
        // 他のGit処理と排他的な実装とする
        if !app.app_state.ui_state.has_process() {
            app.app_state.ui_state.file_screen_state.reset_cursor();
            app.app_state.ui_state.file_screen_state.focus = FileScreenFocus::Files;
            app.app_state
                .ui_state
                .file_screen_state
                .file_select
                .selected_index = 0;
            app.app_state
                .ui_state
                .file_screen_state
                .unstaged_cursor
                .selected_index = 0;
            app.app_state
                .ui_state
                .file_screen_state
                .staged_cursor
                .selected_index = 0;

            // Fileスクリーンへ変更
            app.app_state.ui_state.current_screen = screen;
            // Fileスクリーンへ遷移の場合は選択されているファイルのdiffを読み込み
            // staged_fileとunstaged_fileがどちらも空の場合は読み込む
            if !app.app_state.repo_state.files.is_empty() {
                app.app_state
                    .ui_state
                    .set_active_process("loading file detail...");
                runner::exec_get_file_diff(app.git_service.clone(), app.sender.clone());
                runner::exec_get_staged_file_diff(app.git_service.clone(), app.sender.clone());
            }
        } else {
            app.app_state
                .ui_state
                .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
        }
    } else {
        app.app_state.ui_state.current_screen = screen;
    }
    Ok(true)
}

/// コマンドパレットを開く
fn open_command_palette(app: &mut Application) -> Result<bool> {
    let state = CommandDialogState {};
    let textarea = TextArea::default();
    app.app_state.ui_state.dialog = Some(Dialog::CommandPalette { state, textarea });
    Ok(true)
}

/// Helpダイアログを開く
fn open_help_dialog(app: &mut Application) -> Result<bool> {
    let state = HelpDialogState::new(help_line_count());
    app.app_state.ui_state.dialog = Some(Dialog::Help(state));
    Ok(true)
}

/// Branch作成ダイアログを開く
fn open_branch_create_dialog(app: &mut Application) -> Result<bool> {
    let state = BranchCreateDialogState {};
    let textarea = TextArea::default();
    app.app_state.ui_state.dialog = Some(Dialog::BranchCreate { state, textarea });
    Ok(true)
}

/// Commitダイアログを開く
fn open_commit_dialog(app: &mut Application, operation: Operation) -> Result<bool> {
    let repo_state = &app.app_state.repo_state;
    let file_screen_state = &app.app_state.ui_state.file_screen_state;

    if (repo_state.files.is_empty() || file_screen_state.staged_view.is_empty())
        && operation == Operation::Commit
    {
        return Ok(false);
    }
    // コミットメッセージの取得
    let message = match operation {
        Operation::Amend => {
            let index = app
                .app_state
                .ui_state
                .log_screen_state
                .selection
                .selected_index;
            let commit = app
                .app_state
                .repo_state
                .commits
                .get(index)
                .ok_or_eyre("failed get target commit")?;
            Some(commit.message.to_string())
        }
        Operation::RebaseSquash => create_squash_message(app),
        _ => None,
    };
    let textarea = if let Some(msg) = message {
        TextArea::from(msg.lines())
    } else {
        TextArea::default()
    };
    let state = CommitDialogState { operation };
    app.app_state.ui_state.dialog = Some(Dialog::Commit { state, textarea });
    Ok(true)
}

fn create_squash_message(app: &Application) -> Option<String> {
    let commits = &app.app_state.repo_state.commits;
    let state = &app.app_state.ui_state.log_screen_state;
    match (state.select_to, state.select_from) {
        (Some(t), Some(f)) => {
            let from = f.min(t);
            let to = f.max(t);
            let target_commits = &commits[from..to + 1];
            Some(
                target_commits
                    .iter()
                    .rev()
                    .enumerate()
                    .map(|(index, commit)| {
                        format!(
                            "# This is the commit message #{}\n{}",
                            index + 1,
                            commit.message
                        )
                    })
                    .collect::<Vec<String>>()
                    .join("\n\n"),
            )
        }
        _ => None,
    }
}

/// 選択カーソルを次へ
fn select_next(app: &mut Application) -> Result<bool> {
    if let Some(dialog) = app.app_state.ui_state.dialog.as_mut() {
        match dialog {
            Dialog::BranchMerge(state) => {
                state.selected_option.select_next(3);
            }
            Dialog::ResetConfirm(state) => {
                state.mode.select_next(3);
            }
            Dialog::RevertConfirmDialog(state) if state.is_merge => {
                state.mainline.select_next(state.parent_count);
            }
            Dialog::CombineCommitDialog(state) => {
                state.mode.select_next(2);
            }
            Dialog::SelectRemoteDialog(state) => {
                let remotes = &app.app_state.repo_state.remotes;
                state.selection.select_next(remotes.len());
            }
            Dialog::SelectRemoteBranchDialog(state) => {
                let branches = &app.app_state.repo_state.get_remote_branches();
                state.selection.select_next(branches.len());
            }
            Dialog::Help(state) => {
                state.scroll.select_next(state.total_lines);
            }
            _ => {}
        };
    } else {
        match &app.app_state.ui_state.current_screen {
            Screen::Log => match app.app_state.ui_state.log_screen_state.mode {
                Mode::List => {
                    let item_count = app.app_state.repo_state.commits.len();
                    app.app_state
                        .ui_state
                        .log_screen_state
                        .selection
                        .select_next(item_count);
                }
                Mode::Detail => {
                    let item_count = app.app_state.ui_state.log_screen_state.detail_len;
                    app.app_state
                        .ui_state
                        .log_screen_state
                        .detail_scroll
                        .select_next(item_count);
                }
                Mode::MultiSelect => {}
            },
            Screen::File => match app.app_state.ui_state.file_screen_state.focus {
                FileScreenFocus::Files => {
                    let cnt = app.app_state.repo_state.files.len();
                    app.app_state
                        .ui_state
                        .file_screen_state
                        .file_select
                        .select_next(cnt);
                }
                FileScreenFocus::StagedHunks => {
                    let file_index = app
                        .app_state
                        .ui_state
                        .file_screen_state
                        .file_select
                        .selected_index;
                    let file = app
                        .app_state
                        .repo_state
                        .files
                        .get(file_index)
                        .ok_or_eyre("failed get selected file")?;
                    let select_view = app
                        .app_state
                        .ui_state
                        .file_screen_state
                        .staged_view
                        .iter()
                        .find(|f| f.matches_path(&file.path))
                        .ok_or_eyre("faild search staged file by file path")?;
                    let cnt = select_view
                        .file
                        .hunks
                        .iter()
                        .map(|hunk| hunk.lines.len() + 1)
                        .sum::<usize>();
                    app.app_state
                        .ui_state
                        .file_screen_state
                        .staged_cursor
                        .select_next(cnt);
                }
                FileScreenFocus::UnstagedHunks => {
                    let file_index = app
                        .app_state
                        .ui_state
                        .file_screen_state
                        .file_select
                        .selected_index;
                    let file = app
                        .app_state
                        .repo_state
                        .files
                        .get(file_index)
                        .ok_or_eyre("failed get selected file")?;
                    let select_view = app
                        .app_state
                        .ui_state
                        .file_screen_state
                        .unstaged_view
                        .iter()
                        .find(|f| f.matches_path(&file.path))
                        .ok_or_eyre("faild search unstaged file by file path")?;
                    let cnt = select_view
                        .file
                        .hunks
                        .iter()
                        .map(|hunk| hunk.lines.len() + 1)
                        .sum::<usize>();
                    app.app_state
                        .ui_state
                        .file_screen_state
                        .unstaged_cursor
                        .select_next(cnt);
                }
            },
            Screen::Branch => {
                let state = &mut app.app_state.ui_state.branch_screen_state;
                match state.mode {
                    Mode::List => {
                        let count = app.app_state.repo_state.branches.len();
                        state.selection.select_next(count);
                    }
                    Mode::Detail => {
                        let count = state.commits.as_deref().unwrap_or_default().len();
                        state.detail_selection.select_next(count);
                    }
                    Mode::MultiSelect => {}
                };
            }
            Screen::Tag => {
                let state = &mut app.app_state.ui_state.tag_screen_state;
                match state.mode {
                    TagScreenMode::List => {
                        let count = app.app_state.repo_state.tags.len();
                        state.tag_selection.select_next(count);
                    }
                    TagScreenMode::TagDetail => (),
                    _ => (),
                }
            }
            Screen::Stash => {
                let state = &mut app.app_state.ui_state.stash_screen_state;
                match state.mode {
                    Mode::List => {
                        let item_count = app.app_state.repo_state.stashes.len();
                        state.selection.select_next(item_count);
                    }
                    Mode::Detail => {
                        let item_count = state.patch_line_count;
                        state.detail_scroll.select_next(item_count);
                    }
                    _ => {}
                }
            }
        };
    }
    Ok(true)
}

/// 選択カーソルを前へ
fn select_prev(app: &mut Application) -> Result<bool> {
    if let Some(dialog) = app.app_state.ui_state.dialog.as_mut() {
        match dialog {
            Dialog::BranchMerge(state) => {
                state.selected_option.select_prev();
            }
            Dialog::ResetConfirm(state) => {
                state.mode.select_prev();
            }
            Dialog::RevertConfirmDialog(state) if state.is_merge => {
                state.mainline.select_prev();
            }
            Dialog::CombineCommitDialog(state) => {
                state.mode.select_prev();
            }
            Dialog::SelectRemoteDialog(state) => {
                state.selection.select_prev();
            }
            Dialog::SelectRemoteBranchDialog(state) => {
                state.selection.select_prev();
            }
            Dialog::Help(state) => {
                state.scroll.select_prev();
            }
            _ => {}
        };
    } else {
        match &app.app_state.ui_state.current_screen {
            Screen::Log => match app.app_state.ui_state.log_screen_state.mode {
                Mode::List => {
                    app.app_state
                        .ui_state
                        .log_screen_state
                        .selection
                        .select_prev();
                }
                Mode::Detail => {
                    app.app_state
                        .ui_state
                        .log_screen_state
                        .detail_scroll
                        .select_prev();
                }
                Mode::MultiSelect => {}
            },
            Screen::File => match app.app_state.ui_state.file_screen_state.focus {
                FileScreenFocus::Files => {
                    app.app_state
                        .ui_state
                        .file_screen_state
                        .file_select
                        .select_prev();
                }
                FileScreenFocus::StagedHunks => {
                    app.app_state
                        .ui_state
                        .file_screen_state
                        .staged_cursor
                        .select_prev();
                }
                FileScreenFocus::UnstagedHunks => {
                    app.app_state
                        .ui_state
                        .file_screen_state
                        .unstaged_cursor
                        .select_prev();
                }
            },
            Screen::Branch => {
                let state = &mut app.app_state.ui_state.branch_screen_state;
                match state.mode {
                    Mode::List => {
                        state.selection.select_prev();
                    }
                    Mode::Detail => {
                        state.detail_selection.select_prev();
                    }
                    Mode::MultiSelect => {}
                };
            }
            Screen::Tag => {
                let state = &mut app.app_state.ui_state.tag_screen_state;
                match state.mode {
                    TagScreenMode::List => state.tag_selection.select_prev(),
                    TagScreenMode::TagDetail => state.deteil_selection.select_prev(),
                    _ => (),
                }
            }
            Screen::Stash => {
                let state = &mut app.app_state.ui_state.stash_screen_state;
                match state.mode {
                    Mode::List => {
                        state.selection.select_prev();
                    }
                    Mode::Detail => {
                        state.detail_scroll.select_prev();
                    }
                    _ => {}
                };
            }
        };
    }
    Ok(true)
}

/// カーソルを大きく上に移動
fn jump_up(app: &mut Application) -> Result<bool> {
    let ui_state = &mut app.app_state.ui_state;
    if let Some(dialog) = ui_state.dialog.as_mut() {
        if let Dialog::Help(state) = dialog {
            state.scroll.jump_up();
        }
        return Ok(true);
    }
    match ui_state.current_screen {
        Screen::Log => {
            if ui_state.log_screen_state.mode == Mode::List {
                ui_state.log_screen_state.selection.jump_up();
            }
            if ui_state.log_screen_state.mode == Mode::Detail {
                ui_state.log_screen_state.detail_scroll.jump_up();
            }
        }
        Screen::File => {
            let screen_state = &mut ui_state.file_screen_state;
            match screen_state.focus {
                FileScreenFocus::Files => screen_state.file_select.jump_up(),
                FileScreenFocus::StagedHunks => screen_state.staged_cursor.jump_up(),
                FileScreenFocus::UnstagedHunks => screen_state.unstaged_cursor.jump_up(),
            }
        }
        Screen::Branch => {
            if ui_state.branch_screen_state.mode == Mode::Detail {
                ui_state.branch_screen_state.detail_selection.jump_up();
            }

            if ui_state.branch_screen_state.mode == Mode::List {
                ui_state.branch_screen_state.selection.jump_up();
            }
        }
        Screen::Tag => {}
        Screen::Stash => {
            let state = &mut app.app_state.ui_state.stash_screen_state;
            match state.mode {
                Mode::List => {
                    state.selection.jump_up();
                }
                Mode::Detail => {
                    state.detail_scroll.jump_up();
                }
                _ => {}
            }
        }
    }
    Ok(true)
}

/// カーソルを大きく下に移動
fn jump_down(app: &mut Application) -> Result<bool> {
    let ui_state = &mut app.app_state.ui_state;
    if let Some(dialog) = ui_state.dialog.as_mut() {
        if let Dialog::Help(state) = dialog {
            state.scroll.jump_down(state.total_lines);
        }
        return Ok(true);
    }
    let repo_state = &app.app_state.repo_state;
    match ui_state.current_screen {
        Screen::Log => {
            if ui_state.log_screen_state.mode == Mode::List {
                let commits = &repo_state.commits;
                ui_state.log_screen_state.selection.jump_down(commits.len());
            }
            if ui_state.log_screen_state.mode == Mode::Detail {
                let item_count = ui_state.log_screen_state.detail_len;
                ui_state
                    .log_screen_state
                    .detail_scroll
                    .jump_down(item_count);
            }
        }
        Screen::File => {
            let screen_state = &mut ui_state.file_screen_state;
            let files = &repo_state.files;
            match screen_state.focus {
                FileScreenFocus::Files => {
                    let item_count = repo_state.files.len();
                    screen_state.file_select.jump_down(item_count);
                }
                FileScreenFocus::StagedHunks => {
                    let file_view = screen_state
                        .get_selected_staged_view(files)
                        .ok_or_eyre("failed selected staged file view")?;
                    let item_count: usize = file_view
                        .file
                        .hunks
                        .iter()
                        .map(|hunk| hunk.lines.len() + 1)
                        .sum();
                    screen_state.staged_cursor.jump_down(item_count);
                }
                FileScreenFocus::UnstagedHunks => {
                    let file_view = screen_state
                        .get_selected_unstaged_view(files)
                        .ok_or_eyre("failed selected staged file view")?;
                    let item_count: usize = file_view
                        .file
                        .hunks
                        .iter()
                        .map(|hunk| hunk.lines.len() + 1)
                        .sum();
                    screen_state.unstaged_cursor.jump_down(item_count);
                }
            }
        }
        Screen::Branch => {
            if ui_state.branch_screen_state.mode == Mode::Detail {
                if let Some(commits) = &ui_state.branch_screen_state.commits {
                    ui_state
                        .branch_screen_state
                        .detail_selection
                        .jump_down(commits.len());
                }
            }

            if ui_state.branch_screen_state.mode == Mode::List {
                let item_count = repo_state.branches.len();
                ui_state.branch_screen_state.selection.jump_down(item_count);
            }
        }
        Screen::Tag => {}
        Screen::Stash => {
            let state = &mut app.app_state.ui_state.stash_screen_state;
            match state.mode {
                Mode::List => {
                    let item_count = app.app_state.repo_state.stashes.len();
                    state.selection.jump_down(item_count);
                }
                Mode::Detail => {
                    let item_count = state.patch_line_count;
                    state.detail_scroll.jump_down(item_count);
                }
                _ => {}
            }
        }
    }
    Ok(true)
}

/// 複数選択しながら次へ進む
fn multi_select_next(app: &mut Application) -> Result<bool> {
    let state = &mut app.app_state.ui_state.log_screen_state;
    let count = app.app_state.repo_state.commits.len();
    if state.mode != Mode::MultiSelect {
        state.mode = Mode::MultiSelect;
    }

    if state.select_from.is_none() {
        state.select_from = Some(state.selection.selected_index);
    }
    state.selection.select_next(count);
    state.select_to = Some(state.selection.selected_index);
    Ok(true)
}

/// 複数選択しながら前へ戻る
fn multi_select_prev(app: &mut Application) -> Result<bool> {
    let state = &mut app.app_state.ui_state.log_screen_state;
    if state.mode != Mode::MultiSelect {
        state.mode = Mode::MultiSelect;
    }

    if state.select_from.is_none() {
        state.select_from = Some(state.selection.selected_index);
    }
    state.selection.select_prev();
    state.select_to = Some(state.selection.selected_index);
    Ok(true)
}

/// 複数選択モードを解除
fn exit_multi_select_mode(app: &mut Application) -> Result<bool> {
    let state = &mut app.app_state.ui_state.log_screen_state;
    state.select_from = None;
    state.select_to = None;
    state.mode = Mode::List;
    Ok(true)
}

/// コミットを選択する
fn select_commit(app: &mut Application) -> Result<bool> {
    // 選択されているコミットの詳細を取得する
    let index = app
        .app_state
        .ui_state
        .log_screen_state
        .selection
        .selected_index;
    if !app.app_state.ui_state.has_process() {
        app.app_state
            .ui_state
            .set_active_process("Fetching Commit Deteil...");
        runner::exec_get_commit_hunk(
            app.git_service.clone(),
            app.sender.clone(),
            &app.app_state.repo_state.commits[index].hash,
        );
    } else {
        app.app_state
            .ui_state
            .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
    }
    Ok(true)
}

/// 取得したコミット詳細をセット
fn set_commit_detail(app: &mut Application, commit_detail: CommitDetail) -> Result<bool> {
    let commit = &app.app_state.repo_state.commits[app
        .app_state
        .ui_state
        .log_screen_state
        .selection
        .selected_index];
    // カーソル位置のリセット
    app.app_state
        .ui_state
        .log_screen_state
        .detail_scroll
        .selected_index = 0;
    // 表示行数を設定する
    app.app_state
        .ui_state
        .log_screen_state
        .set_detail_len(calc_commit_detail_row(&commit_detail, commit));
    app.app_state.ui_state.log_screen_state.mode = Mode::Detail;
    app.app_state.ui_state.log_screen_state.commit_detail = Some(commit_detail);
    app.app_state.ui_state.remove_active_process();
    Ok(true)
}

fn close_detail(app: &mut Application) -> Result<bool> {
    let screen = app.app_state.ui_state.current_screen;
    let state = &mut app.app_state.ui_state;
    match screen {
        Screen::Log => {
            state.log_screen_state.mode = Mode::List;
        }
        Screen::Branch => {
            state.branch_screen_state.mode = Mode::List;
        }
        Screen::Stash => {
            state.stash_screen_state.mode = Mode::List;
        }
        Screen::Tag => {
            state.tag_screen_state.mode = TagScreenMode::List;
        }
        _ => {}
    };
    Ok(true)
}

fn set_file_diff(app: &mut Application, files: Vec<DiffFile>) -> Result<bool> {
    app.app_state.ui_state.file_screen_state.unstaged_view =
        files.into_iter().map(create_view_file).collect();
    app.app_state.ui_state.remove_active_process();
    Ok(true)
}

fn set_staged_file_diff(app: &mut Application, files: Vec<DiffFile>) -> Result<bool> {
    app.app_state.ui_state.file_screen_state.staged_view =
        files.into_iter().map(create_view_file).collect();
    app.app_state.ui_state.remove_active_process();
    Ok(true)
}

fn create_view_file(file: DiffFile) -> DiffFileView {
    let mut vec: Vec<HunkMeta> = Vec::new();
    let mut start: usize = 0;
    for (index, hunk) in file.hunks.iter().enumerate() {
        let end = start + hunk.lines.len() + 1;
        vec.push(HunkMeta { index, start, end });
        start = end
    }
    DiffFileView {
        file,
        hunks_meta: vec,
    }
}

fn select_file(app: &mut Application) -> Result<bool> {
    let repo_state = &app.app_state.repo_state;
    // 変更ファイルがない場合は処理しない
    if repo_state.files.is_empty() {
        return Ok(false);
    }
    // 選択したファイルがindexのみならstaged hunk paneにフォーカス
    // それ意外ならunstaged_file paneにフォーカス
    let index = &app
        .app_state
        .ui_state
        .file_screen_state
        .file_select
        .selected_index;
    let files = &app.app_state.repo_state.files;
    let focus = &mut app.app_state.ui_state.file_screen_state.focus;
    let file = files
        .get(*index)
        .ok_or_eyre("failed to get files from git repository")?;
    let u_view = app
        .app_state
        .ui_state
        .file_screen_state
        .unstaged_view
        .iter()
        .find(|view| view.matches_path(&file.path));
    let s_view = app
        .app_state
        .ui_state
        .file_screen_state
        .staged_view
        .iter()
        .find(|view| view.matches_path(&file.path));

    // バイナリファイルの場合はフォーカス移動なし
    if u_view.is_some_and(|v| v.file.is_binary) || s_view.is_some_and(|v| v.file.is_binary) {
        return Ok(true);
    }

    if file.index_status != FileStatus::Unmodified && file.worktree_status == FileStatus::Unmodified
    {
        *focus = FileScreenFocus::StagedHunks;
    } else {
        *focus = FileScreenFocus::UnstagedHunks;
    }
    Ok(true)
}

fn deselect_file(app: &mut Application) -> Result<bool> {
    app.app_state.ui_state.file_screen_state.focus = FileScreenFocus::Files;
    app.app_state.ui_state.file_screen_state.pending_hunk_focus = None;
    app.app_state
        .ui_state
        .file_screen_state
        .unstaged_cursor
        .selected_index = 0;
    app.app_state
        .ui_state
        .file_screen_state
        .staged_cursor
        .selected_index = 0;
    Ok(true)
}

fn toggle_stage(app: &mut Application) -> Result<bool> {
    match app.app_state.ui_state.file_screen_state.focus {
        FileScreenFocus::StagedHunks => {
            if selected_diff_is_binary(app, true) {
                toggle_selected_file_stage(app, true)
            } else {
                toggle_hunk_stage(app, true)
            }
        }
        FileScreenFocus::UnstagedHunks => {
            if selected_diff_is_binary(app, false) {
                toggle_selected_file_stage(app, false)
            } else {
                toggle_hunk_stage(app, false)
            }
        }
        FileScreenFocus::Files => {
            let files = &app.app_state.repo_state.files;
            if files.is_empty() {
                return Ok(false);
            }
            let state = &app.app_state.ui_state.file_screen_state;
            let file = files
                .get(state.file_select.selected_index)
                .ok_or_eyre("failed get selected file")?;
            toggle_selected_file_stage(app, file.worktree_status == FileStatus::Unmodified)
        }
    }
}

/// バイナリには Hunk がないため、選択中ならファイル全体を切り替える。
fn selected_diff_is_binary(app: &Application, staged: bool) -> bool {
    let state = &app.app_state.ui_state.file_screen_state;
    let files = &app.app_state.repo_state.files;
    let view = if staged {
        state.get_selected_staged_view(files)
    } else {
        state.get_selected_unstaged_view(files)
    };
    view.is_some_and(|view| view.file.is_binary)
}

/// `unstage` が true の場合は index から戻し、それ以外は index へ追加する。
fn toggle_selected_file_stage(app: &mut Application, unstage: bool) -> Result<bool> {
    let files = &app.app_state.repo_state.files;
    let state = &app.app_state.ui_state.file_screen_state;
    let file = files
        .get(state.file_select.selected_index)
        .ok_or_eyre("failed get selected file")?;
    let path = file.path.to_string_lossy().to_string();

    if !app.app_state.ui_state.has_process() {
        app.app_state
            .ui_state
            .set_active_process("Changing file status...");
        if unstage {
            runner::exec_unstage_file(app.git_service.clone(), app.sender.clone(), path);
        } else {
            runner::exec_stage_file(app.git_service.clone(), app.sender.clone(), path);
        }
    } else {
        app.app_state
            .ui_state
            .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
    }
    Ok(true)
}

fn toggle_hunk_stage(app: &mut Application, reverse: bool) -> Result<bool> {
    let file_index = app
        .app_state
        .ui_state
        .file_screen_state
        .file_select
        .selected_index;
    let file_path = &app
        .app_state
        .repo_state
        .files
        .get(file_index)
        .ok_or_eyre("failed get selected file")?
        .path;
    let select_view = {
        let state = &app.app_state.ui_state.file_screen_state;
        if reverse {
            state
                .staged_view
                .iter()
                .find(|f| f.matches_path(file_path))
                .ok_or_eyre("faild search unstaged file by file path")?
        } else {
            state
                .unstaged_view
                .iter()
                .find(|f| f.matches_path(file_path))
                .ok_or_eyre("faild search unstaged file by file path")?
        }
    };
    let index = if reverse {
        app.app_state
            .ui_state
            .file_screen_state
            .staged_cursor
            .selected_index
    } else {
        app.app_state
            .ui_state
            .file_screen_state
            .unstaged_cursor
            .selected_index
    };
    let patch = create_hunk_patch(
        select_view,
        select_view
            .get_selected_hunk(index)
            .ok_or_eyre("failed get selected hunk index")?,
    );
    let is_new_file = select_view.file.old_name.is_none();
    let source_focus = if reverse {
        FileScreenFocus::StagedHunks
    } else {
        FileScreenFocus::UnstagedHunks
    };
    let target_focus = if reverse {
        FileScreenFocus::UnstagedHunks
    } else {
        FileScreenFocus::StagedHunks
    };
    app.app_state.ui_state.file_screen_state.pending_hunk_focus = Some(PendingHunkFocus {
        path: file_path.clone(),
        source_focus,
        target_focus,
        is_new_file,
    });
    if !app.app_state.ui_state.has_process() {
        app.app_state
            .ui_state
            .set_active_process("Changing file status...");
        runner::exec_toggle_hunk_stage(
            app.git_service.clone(),
            app.sender.clone(),
            file_path.to_str().unwrap_or(""),
            patch,
            reverse,
        );
    } else {
        app.app_state
            .ui_state
            .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
    }
    app.app_state
        .ui_state
        .file_screen_state
        .staged_cursor
        .selected_index = 0;
    app.app_state
        .ui_state
        .file_screen_state
        .unstaged_cursor
        .selected_index = 0;
    Ok(true)
}

fn update_textarea(app: &mut Application, key: KeyEvent) -> Result<bool> {
    // コミット作成ダイアログ
    if let Some(Dialog::Commit { state: _, textarea }) = app.app_state.ui_state.dialog.as_mut() {
        textarea.input(key);
    }

    // ブランチ作成ダイアログ
    if let Some(Dialog::BranchCreate { state: _, textarea }) =
        app.app_state.ui_state.dialog.as_mut()
    {
        textarea.input(key);
    }

    // コマンドダイアログ
    if let Some(Dialog::CommandPalette { state: _, textarea }) =
        app.app_state.ui_state.dialog.as_mut()
    {
        textarea.input(key);
    }
    Ok(true)
}

/// コミット実行
fn commit(app: &mut Application, message: &str) -> Result<bool> {
    if !app.app_state.ui_state.has_process() {
        app.app_state.ui_state.set_active_process("Commiting...");
        runner::exec_commit(app.git_service.clone(), app.sender.clone(), message);
    } else {
        app.app_state
            .ui_state
            .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
    }
    Ok(true)
}

fn set_commits(app: &mut Application, commits: Vec<Commit>) -> Result<bool> {
    let state = &mut app.app_state.ui_state.branch_screen_state;
    state.mode = Mode::Detail;
    state.commits = Some(commits);
    app.app_state.ui_state.remove_active_process();
    Ok(true)
}

/// コミットメッセージの修正
fn amend_commit(app: &mut Application, message: String) -> Result<bool> {
    if let Some(Dialog::Commit {
        state: _,
        textarea: _,
    }) = &app.app_state.ui_state.dialog.take()
    {
        // 選択したコミットがHEADか判定
        let head_hash = &app
            .app_state
            .repo_state
            .commits
            .first()
            .ok_or_eyre("failed get HEAD commit hash")?
            .hash;
        let index = app
            .app_state
            .ui_state
            .log_screen_state
            .selection
            .selected_index;
        let commit = app
            .app_state
            .repo_state
            .commits
            .get(index)
            .ok_or_eyre("failed get target commit")?;
        if !app.app_state.ui_state.has_process() {
            if &commit.hash == head_hash {
                // git commit --amendを実行
                runner::exec_amend_commit(app.git_service.clone(), app.sender.clone(), message);
            } else {
                // reword, editファイルを生成
                let commits = &app.app_state.repo_state.commits[0..=index];
                let todo_path = file::create_reword_todo_file(
                    commits,
                    &commit.hash,
                    &app.app_state.temp_file_dir,
                )?;
                let reword_path = file::create_reword_file(&message, &app.app_state.temp_file_dir)?;

                // git rebase -iを実行
                runner::exec_interactive_rebase(
                    app.git_service.clone(),
                    app.sender.clone(),
                    todo_path,
                    reword_path,
                    commits[index].hash.clone(),
                    "Edit commit message".to_string(),
                );
            }
        } else {
            show_has_process_alert(app);
        }
    }
    Ok(true)
}

/// ブランチの選択
fn select_branch(app: &mut Application) -> Result<bool> {
    let branches = &app.app_state.repo_state.branches;
    let state = &mut app.app_state.ui_state.branch_screen_state;
    let index = state.selection.selected_index;
    let branch_name = &branches
        .get(index)
        .ok_or_eyre("failed get branch name")?
        .name;
    state.detail_selection.selected_index = 0;
    if !app.app_state.ui_state.has_process() {
        app.app_state
            .ui_state
            .set_active_process("loading branch detail...");
        runner::exec_load_log_by_branch(app.git_service.clone(), app.sender.clone(), branch_name);
    } else {
        app.app_state
            .ui_state
            .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
    }
    Ok(true)
}

/// ブランチの切り替え
fn switch_branch(app: &mut Application) -> Result<bool> {
    let branches = &app.app_state.repo_state.branches;
    let index = app
        .app_state
        .ui_state
        .branch_screen_state
        .selection
        .selected_index;
    if let Some(branch) = branches.get(index) {
        if branch.is_head {
            app.app_state
                .ui_state
                .add_log("Already on the current branch.", OperationLogKind::Alert);
        } else {
            if !app.app_state.ui_state.has_process() {
                app.app_state
                    .ui_state
                    .set_active_process("Switching branch...");
                runner::exec_switch_branch(
                    app.git_service.clone(),
                    app.sender.clone(),
                    &branch.name,
                );
            } else {
                app.app_state
                    .ui_state
                    .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
            }
        }
    }
    Ok(true)
}

/// ブランチ削除ダイアログを開く
fn open_branch_delete_dialog(app: &mut Application) -> Result<bool> {
    let branches = &app.app_state.repo_state.branches;
    let index = app
        .app_state
        .ui_state
        .branch_screen_state
        .selection
        .selected_index;
    if let Some(branch) = branches.get(index) {
        if branch.is_head {
            app.app_state.ui_state.add_log(
                format!("Cannot delete the current branch '{}'", branch.name),
                OperationLogKind::Alert,
            );
            return Ok(true);
        }
        let state = BranchDeleteDialogState::new(&branch.name);
        app.app_state.ui_state.dialog = Some(Dialog::BranchDelete(state));
    }
    Ok(true)
}

/// ブランチ削除オプションを切り替える
fn toggle_branch_delete_option(app: &mut Application) -> Result<bool> {
    if let Some(Dialog::BranchDelete(state)) = &mut app.app_state.ui_state.dialog {
        state.selected_option = state.selected_option.toggle();
    }
    Ok(true)
}

/// ブランチ削除を実行する
fn confirm_delete_branch(app: &mut Application) -> Result<bool> {
    if let Some(Dialog::BranchDelete(state)) = &app.app_state.ui_state.dialog.take() {
        let branch_name = state.branch_name.clone();
        let force = state.selected_option == BranchDeleteOption::Force;
        if !app.app_state.ui_state.has_process() {
            app.app_state
                .ui_state
                .set_active_process(&format!("Deleting branch '{}'...", branch_name));
            runner::exec_delete_branch(
                app.git_service.clone(),
                app.sender.clone(),
                branch_name,
                force,
            );
        } else {
            app.app_state
                .ui_state
                .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
        }
    }
    Ok(true)
}

/// ブランチ作成
fn create_branch(app: &mut Application, branch_name: &str) -> Result<bool> {
    if let Some(Dialog::BranchCreate {
        state: _,
        textarea: _,
    }) = &app.app_state.ui_state.dialog.take()
    {
        if !app.app_state.ui_state.has_process() {
            app.app_state
                .ui_state
                .set_active_process(&format!("Creating branch '{}'...", branch_name));
            runner::exec_create_branch(app.git_service.clone(), app.sender.clone(), branch_name);
        } else {
            app.app_state
                .ui_state
                .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
        }
    }
    Ok(true)
}

fn open_merge_dialog(app: &mut Application) -> Result<bool> {
    // 現在ヘッドのブランチの場合はアラートを出す -> ダイアログは開かない
    let branches = &app.app_state.repo_state.branches;
    let index = app
        .app_state
        .ui_state
        .branch_screen_state
        .selection
        .selected_index;
    if let Some(branch) = branches.get(index) {
        if branch.is_head {
            app.app_state.ui_state.add_log(
                "Cannot merge a branch into itself.",
                OperationLogKind::Alert,
            );
            return Ok(true);
        }
        let state = BranchMergeDialogState::new(&branch.name);
        app.app_state.ui_state.dialog = Some(Dialog::BranchMerge(state));
    }
    Ok(true)
}

// マージ処理の確定
fn confirm_merge_branch(app: &mut Application, branch_name: &str) -> Result<bool> {
    // 選択オプションの特定
    if let Some(Dialog::BranchMerge(state)) = &app.app_state.ui_state.dialog.take() {
        let index = state.selected_option.selected_index;
        let option = MergeOption::from_index(index).ok_or_eyre("failed to get merge option!")?;
        // マージ確認ダイアログの消去
        app.app_state.ui_state.dialog = None;
        // 実行
        if !app.app_state.ui_state.has_process() {
            app.app_state
                .ui_state
                .set_active_process(&format!("Merging branch '{}'...", branch_name));
            runner::exec_merge_branch(
                app.git_service.clone(),
                app.sender.clone(),
                branch_name,
                option,
            );
        } else {
            app.app_state
                .ui_state
                .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
        }
    }
    Ok(true)
}

/// Push前の準備作業
/// リモートの保有数によって処理を変更
fn prepare_push(app: &mut Application) -> Result<bool> {
    if !app.app_state.ui_state.has_process() {
        // Upstreamの有無を確認して対応を変更する
        runner::exec_check_upstream(app.git_service.clone(), app.sender.clone(), Operation::Push);
    } else {
        app.app_state
            .ui_state
            .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
    }
    Ok(true)
}

/// リベース前の準備
fn prepare_rebase(app: &mut Application) -> Result<bool> {
    // ブランチ名の取り出し
    let index = app
        .app_state
        .ui_state
        .branch_screen_state
        .selection
        .selected_index;
    if let Some(branch) = app.app_state.repo_state.branches.get(index) {
        // 確認ダイアログ表示用のメッセージ
        let message = format!("Rebase current branch onto '{}'?", branch.name);
        // ConfirmDialogの作成
        let on_confirm = Message::Rebase(branch.name.clone());
        app.app_state.ui_state.dialog = Some(Dialog::Confirm(ConfirmDialogState {
            message,
            on_confirm,
        }));
    } else {
        // エラー処理
        bail!("failed to get branch name.");
    }
    Ok(true)
}

/// リベース実行
fn rebase(app: &mut Application, branch_name: &str) -> Result<bool> {
    if !app.app_state.ui_state.has_process() {
        runner::exec_rebase(app.git_service.clone(), app.sender.clone(), branch_name);
    } else {
        app.app_state
            .ui_state
            .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
    }
    Ok(true)
}

/// プッシュ前の確認ダイアログを表示
fn open_push_confirm_dialog(app: &mut Application, remote: String) -> Result<bool> {
    // カレントブランチ
    let branch = app
        .app_state
        .repo_state
        .current_branch()
        .ok_or_eyre("failed get target branch.")?;
    let state = PushConfirmDialogState {
        remote: remote.to_string(),
        branch_name: branch.name.to_string(),
        on_confirm: Message::Push {
            remote,
            branch_name: branch.name.clone(),
            has_upstream: false,
        },
    };
    app.app_state.ui_state.dialog = Some(Dialog::PushConfirm(state));
    Ok(true)
}

fn handle_push_confirm_dialog_accepted(app: &mut Application) -> Result<bool> {
    if let Some(Dialog::PushConfirm(state)) = &mut app.app_state.ui_state.dialog.as_mut() {
        let message = std::mem::replace(&mut state.on_confirm, Message::None);
        app.app_state.ui_state.dialog = None;
        update(message, app)?;
    }
    Ok(true)
}

/// 確認ダイアログで確認した後のPushアクション
fn push(
    app: &mut Application,
    remote: &str,
    branch_name: &str,
    has_upstream: bool,
) -> Result<bool> {
    if !app.app_state.ui_state.has_process() {
        app.app_state
            .ui_state
            .set_active_process("Pushing branch...");
        runner::exec_push(
            app.git_service.clone(),
            app.sender.clone(),
            remote,
            branch_name,
            has_upstream,
        );
    } else {
        app.app_state
            .ui_state
            .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
    }
    Ok(true)
}

/// 確認ダイアログでの確認後のアクション
fn handle_confirm_dialog_accepted(app: &mut Application) -> Result<bool> {
    if let Some(Dialog::Confirm(state)) = app.app_state.ui_state.dialog.as_mut() {
        let message = std::mem::replace(&mut state.on_confirm, Message::None);
        app.app_state.ui_state.dialog = None;
        update(message, app)?; // update関数を再帰呼び出し
    }
    Ok(true)
}

fn prepare_pull(app: &mut Application) -> Result<bool> {
    if !app.app_state.ui_state.has_process() {
        app.app_state
            .ui_state
            .set_active_process("Checking upstream...");
        runner::exec_check_upstream(app.git_service.clone(), app.sender.clone(), Operation::Pull);
    } else {
        app.app_state
            .ui_state
            .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
    }
    Ok(true)
}

fn confirm_upstream(
    app: &mut Application,
    has_upstream: bool,
    operation: Operation,
) -> Result<bool> {
    app.app_state.ui_state.remove_active_process();
    match operation {
        Operation::Pull => {
            if has_upstream {
                pull(app, None)?;
            } else {
                // TODO: アップストリームを持たない場合はリモートブランチから選ぶようにする
                app.app_state.ui_state.dialog = Some(Dialog::SelectRemoteBranchDialog(
                    SelectRemoteBranchDialogState::default(),
                ))
            }
        }
        Operation::Push => {
            if has_upstream {
                // 確認ダイアログ表示用のメッセージ
                let message = "Push the current branch to its upstream?".to_string();
                // ConfirmDialogの作成
                let on_confirm = Message::Push {
                    remote: "".to_string(),
                    branch_name: "".to_string(),
                    has_upstream: true,
                };
                app.app_state.ui_state.dialog = Some(Dialog::Confirm(ConfirmDialogState {
                    message,
                    on_confirm,
                }));
            } else {
                let remotes = &app.app_state.repo_state.remotes;
                if remotes.len() > 1 {
                    // リモートが二つ以上ある場合は選択ダイアログを開く
                    open_select_remote_dialog(app, Operation::Push)?;
                } else if remotes.len() == 1 {
                    // リモートが一つのみである場合は確認ダイアログを開く
                    if let Some(remote) = remotes.first() {
                        open_push_confirm_dialog(app, remote.clone())?;
                    }
                } else {
                    app.app_state
                        .ui_state
                        .add_log("No remotes configured.", OperationLogKind::Error);
                }
            }
        }
        _ => {}
    }
    Ok(true)
}

fn on_remote_branch_selected(app: &mut Application) -> Result<bool> {
    let branches = app.app_state.repo_state.get_remote_branches();
    if let Some(Dialog::SelectRemoteBranchDialog(state)) = &app.app_state.ui_state.dialog.take() {
        let index = state.selection.selected_index;
        let Some(branch) = branches.get(index) else {
            bail!("failed to get remote branch");
        };
        pull(app, Some(branch.name.clone()))?;
    }
    Ok(true)
}

fn open_select_remote_dialog(app: &mut Application, operation: Operation) -> Result<bool> {
    let state = SelectRemoteDialogState::new(operation);
    app.app_state.ui_state.dialog = Some(Dialog::SelectRemoteDialog(state));
    Ok(true)
}

fn on_remote_selected(app: &mut Application) -> Result<bool> {
    if let Some(Dialog::SelectRemoteDialog(state)) = &app.app_state.ui_state.dialog.take() {
        let index = state.selection.selected_index;
        let remotes = &app.app_state.repo_state.remotes;
        let Some(remote) = remotes.get(index) else {
            return Ok(false);
        };

        // operationによって場合分け
        match state.operation {
            Operation::Push => {
                return open_push_confirm_dialog(app, remote.to_string());
            }
            Operation::Fetch => {
                return fetch(app, remote.to_string());
            }
            _ => {}
        };
    }
    Ok(true)
}

fn pull(app: &mut Application, remote_branch: Option<String>) -> Result<bool> {
    if !app.app_state.ui_state.has_process() {
        app.app_state.ui_state.set_active_process("Pulling...");

        runner::exec_pull(app.git_service.clone(), app.sender.clone(), remote_branch);
    } else {
        app.app_state
            .ui_state
            .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
    }
    Ok(true)
}

fn open_confirm_dialog(
    app: &mut Application,
    message: String,
    on_confirm: Message,
) -> Result<bool> {
    app.app_state.ui_state.dialog = Some(Dialog::Confirm(ConfirmDialogState {
        message,
        on_confirm,
    }));
    Ok(true)
}

fn prepare_dicard_hunk(app: &mut Application) -> Result<bool> {
    let file_index = app
        .app_state
        .ui_state
        .file_screen_state
        .file_select
        .selected_index;
    let file_path = &app
        .app_state
        .repo_state
        .files
        .get(file_index)
        .ok_or_eyre("failed get selected file")?
        .path;
    let select_view = {
        let state = &app.app_state.ui_state.file_screen_state;
        state
            .unstaged_view
            .iter()
            .find(|f| f.matches_path(file_path))
            .ok_or_eyre("faild search unstaged file by file path")?
    };
    let index = app
        .app_state
        .ui_state
        .file_screen_state
        .unstaged_cursor
        .selected_index;
    let patch = create_hunk_patch(
        select_view,
        select_view
            .get_selected_hunk(index)
            .ok_or_eyre("failed get selected hunk index")?,
    );
    let message = "Discard changes in this hunk?".to_string();
    let on_confirm = Message::DiscardHunkChanges {
        file: file_path.to_string_lossy().to_string(),
        patch,
    };
    open_confirm_dialog(app, message, on_confirm)?;
    Ok(true)
}

fn discard_hunk(app: &mut Application, file: String, patch: String) -> Result<bool> {
    if !app.app_state.ui_state.has_process() {
        runner::exec_discard_hunk(app.git_service.clone(), app.sender.clone(), file, patch);
    } else {
        app.app_state
            .ui_state
            .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
    }
    Ok(true)
}

fn prepare_discard_file(app: &mut Application) -> Result<bool> {
    let files = &app.app_state.repo_state.files;
    if files.is_empty() {
        return Ok(false);
    }
    let state = &app.app_state.ui_state.file_screen_state;
    let file = files
        .get(state.file_select.selected_index)
        .ok_or_eyre("failed get selected file")?;
    // worktreeの状態が変更と削除のみ対象とする
    if file.worktree_status == FileStatus::Modified || file.worktree_status == FileStatus::Deleted {
        let path = file.path.to_string_lossy().to_string();
        let message = format!("Dicard changes to '{}'", path);
        let on_confirm = Message::DiscardChanges { file: path };
        open_confirm_dialog(app, message, on_confirm)?;
    } else {
        app.app_state.ui_state.add_log(
            "Cannot discard changes: the selected file has no worktree changes.",
            OperationLogKind::Alert,
        );
    }
    Ok(true)
}

fn discard_file(app: &mut Application, file: String) -> Result<bool> {
    if !app.app_state.ui_state.has_process() {
        runner::exec_discard_file(app.git_service.clone(), app.sender.clone(), file);
    } else {
        app.app_state
            .ui_state
            .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
    }
    Ok(true)
}

fn prepare_reset(app: &mut Application) -> Result<bool> {
    let index = app
        .app_state
        .ui_state
        .log_screen_state
        .selection
        .selected_index;
    let commits = &app.app_state.repo_state.commits;
    let commit = commits.get(index).ok_or_eyre("failed get target commit")?;
    app.app_state.ui_state.dialog = Some(Dialog::ResetConfirm(ResetConfirmDialogState::new(
        &commit.hash,
        &commit.message,
    )));
    Ok(true)
}

fn reset(app: &mut Application) -> Result<bool> {
    // リセット
    if let Some(Dialog::ResetConfirm(state)) = &app.app_state.ui_state.dialog {
        let mode = match state.mode.selected_index {
            0 => ResetMode::Mixed,
            1 => ResetMode::Soft,
            2 => ResetMode::Hard,
            _ => ResetMode::Mixed,
        };
        if !app.app_state.ui_state.has_process() {
            runner::exec_reset_commit(
                app.git_service.clone(),
                app.sender.clone(),
                state.target_commit_hash.clone(),
                mode,
            );
        } else {
            show_has_process_alert(app);
        }
    }
    // 確認画面を閉じる
    app.app_state.ui_state.dialog = None;
    Ok(true)
}

fn prepare_revert(app: &mut Application) -> Result<bool> {
    let index = app
        .app_state
        .ui_state
        .log_screen_state
        .selection
        .selected_index;
    let commit = app
        .app_state
        .repo_state
        .commits
        .get(index)
        .ok_or_eyre("failed get target commit")?;
    app.app_state.ui_state.dialog = Some(Dialog::RevertConfirmDialog(RevertConfirmDialogState {
        target_commit_hash: commit.hash.clone(),
        target_commit_message: commit.message.clone(),
        is_merge: commit.parents.len() > 1,
        parent_count: commit.parents.len(),
        parent_hashes: commit.parents.clone(),
        mainline: Default::default(),
    }));
    Ok(true)
}

fn revert(app: &mut Application) -> Result<bool> {
    if let Some(Dialog::RevertConfirmDialog(state)) = &app.app_state.ui_state.dialog {
        if !app.app_state.ui_state.has_process() {
            let mainline = state.is_merge.then_some(state.mainline.selected_index + 1);
            runner::exec_revert_commit(
                app.git_service.clone(),
                app.sender.clone(),
                state.target_commit_hash.clone(),
                mainline,
            );
        } else {
            show_has_process_alert(app);
        }
    }
    app.app_state.ui_state.dialog = None;
    Ok(true)
}

fn show_has_process_alert(app: &mut Application) {
    app.app_state
        .ui_state
        .add_log(PROCESS_PENDING_MSG, OperationLogKind::Alert);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        git::{
            model::{GitFile, RepositoryState},
            service::GitService,
        },
        ui::model::{FileScreenFocus, ProgressDialogState},
    };
    use std::{path::PathBuf, sync::mpsc};

    fn create_test_app() -> Application {
        let (sender, receiver) = mpsc::channel();
        Application {
            app_state: Default::default(),
            git_service: GitService::init(PathBuf::from(".")),
            sender,
            receiver,
        }
    }

    fn git_file(path: &str, index_status: FileStatus, worktree_status: FileStatus) -> GitFile {
        GitFile {
            path: PathBuf::from(path),
            index_status,
            worktree_status,
        }
    }

    fn pending_hunk_focus(
        path: &str,
        source_focus: FileScreenFocus,
        target_focus: FileScreenFocus,
        is_new_file: bool,
    ) -> PendingHunkFocus {
        PendingHunkFocus {
            path: PathBuf::from(path),
            source_focus,
            target_focus,
            is_new_file,
        }
    }

    fn service_result(repo_state: RepositoryState) -> ServiceResult {
        #[cfg(unix)]
        use std::os::unix::process::ExitStatusExt;
        #[cfg(windows)]
        use std::os::windows::process::ExitStatusExt;

        ServiceResult {
            snapshot: RepositorySnapshot {
                repo_state,
                unstaged_files: vec![],
                staged_files: vec![],
            },
            output: std::process::Output {
                #[cfg(any(unix, windows))]
                status: ExitStatusExt::from_raw(0),
                #[cfg(not(any(unix, windows)))]
                status: todo!(),
                stdout: Vec::new(),
                stderr: Vec::new(),
            },
        }
    }

    #[test]
    fn test_update_navigate_to() {
        let mut app = create_test_app();
        assert_eq!(app.app_state.ui_state.current_screen, Screen::Log);

        let _ = update(Message::NavigateTo(Screen::Branch), &mut app);
        assert_eq!(app.app_state.ui_state.current_screen, Screen::Branch);

        let _ = update(Message::NavigateTo(Screen::File), &mut app);
        assert_eq!(app.app_state.ui_state.current_screen, Screen::File);
    }

    #[test]
    fn test_update_dialog_open_close() {
        let mut app = create_test_app();
        assert!(app.app_state.ui_state.dialog.is_none());

        let _ = update(Message::OpenCommandPalette, &mut app);
        assert!(matches!(
            app.app_state.ui_state.dialog,
            Some(Dialog::CommandPalette {
                state: _,
                textarea: _
            })
        ));

        let _ = update(Message::CloseDialog, &mut app);
        assert!(app.app_state.ui_state.dialog.is_none());

        let _ = update(Message::OpenBranchCreateDialog, &mut app);
        assert!(matches!(
            app.app_state.ui_state.dialog,
            Some(Dialog::BranchCreate {
                state: _,
                textarea: _
            })
        ));

        let _ = update(Message::CloseDialog, &mut app);
        assert!(app.app_state.ui_state.dialog.is_none());
    }

    #[test]
    fn test_update_quit() {
        let mut app = create_test_app();
        assert!(!app.app_state.is_quit);

        let _ = update(Message::Quit, &mut app);
        assert!(app.app_state.is_quit);
    }

    #[test]
    fn test_update_git_finished_and_failed() {
        let mut app = create_test_app();
        app.app_state.ui_state.dialog = Some(Dialog::Progress(ProgressDialogState {
            text: "Loading".to_string(),
        }));

        let new_repo_state = RepositoryState::default();
        let _ = update(
            Message::GitFinished(
                service_result(new_repo_state),
                "Git command executed successfully".to_string(),
            ),
            &mut app,
        );
        assert!(app.app_state.ui_state.dialog.is_none());
        assert_eq!(app.app_state.ui_state.operation_log.len(), 1);
        assert_eq!(
            app.app_state.ui_state.operation_log[0].kind(),
            OperationLogKind::Normal
        );

        app.app_state.ui_state.dialog = Some(Dialog::Progress(ProgressDialogState {
            text: "Loading".to_string(),
        }));
        app.app_state.ui_state.file_screen_state.pending_hunk_focus = Some(pending_hunk_focus(
            "new-file.txt",
            FileScreenFocus::UnstagedHunks,
            FileScreenFocus::StagedHunks,
            true,
        ));
        let _ = update(
            Message::GitFailed(color_eyre::eyre::eyre!("Failed")),
            &mut app,
        );
        assert!(app.app_state.ui_state.dialog.is_none());
        assert!(
            app.app_state
                .ui_state
                .file_screen_state
                .pending_hunk_focus
                .is_none()
        );
        assert_eq!(app.app_state.ui_state.operation_log.len(), 2);
        assert_eq!(
            app.app_state.ui_state.operation_log[1].kind(),
            OperationLogKind::Error
        );
    }

    #[test]
    fn finish_git_restores_staged_hunk_focus_by_path() {
        let mut app = create_test_app();
        app.app_state.ui_state.current_screen = Screen::File;
        app.app_state.repo_state.files = vec![
            git_file("other.txt", FileStatus::Modified, FileStatus::Modified),
            git_file("new-file.txt", FileStatus::Untracked, FileStatus::Untracked),
        ];
        app.app_state
            .ui_state
            .file_screen_state
            .file_select
            .selected_index = 1;
        app.app_state.ui_state.file_screen_state.focus = FileScreenFocus::UnstagedHunks;
        app.app_state.ui_state.file_screen_state.pending_hunk_focus = Some(pending_hunk_focus(
            "new-file.txt",
            FileScreenFocus::UnstagedHunks,
            FileScreenFocus::StagedHunks,
            true,
        ));

        let new_repo_state = RepositoryState {
            files: vec![
                git_file("new-file.txt", FileStatus::Added, FileStatus::Unmodified),
                git_file("other.txt", FileStatus::Modified, FileStatus::Modified),
            ],
            ..Default::default()
        };
        finish_git(
            service_result(new_repo_state),
            "finish staged hunk operation",
            &mut app,
        )
        .expect("finish staged hunk operation");

        assert_eq!(
            app.app_state
                .ui_state
                .file_screen_state
                .file_select
                .selected_index,
            0
        );
        assert_eq!(
            app.app_state.ui_state.file_screen_state.focus,
            FileScreenFocus::StagedHunks
        );
    }

    #[test]
    fn finish_git_restores_unstaged_hunk_focus_by_path() {
        let mut app = create_test_app();
        app.app_state.ui_state.current_screen = Screen::File;
        app.app_state.repo_state.files = vec![
            git_file("other.txt", FileStatus::Modified, FileStatus::Modified),
            git_file("new-file.txt", FileStatus::Added, FileStatus::Unmodified),
        ];
        app.app_state
            .ui_state
            .file_screen_state
            .file_select
            .selected_index = 1;
        app.app_state.ui_state.file_screen_state.focus = FileScreenFocus::StagedHunks;
        app.app_state.ui_state.file_screen_state.pending_hunk_focus = Some(pending_hunk_focus(
            "new-file.txt",
            FileScreenFocus::StagedHunks,
            FileScreenFocus::UnstagedHunks,
            true,
        ));

        let new_repo_state = RepositoryState {
            files: vec![
                git_file("new-file.txt", FileStatus::Untracked, FileStatus::Untracked),
                git_file("other.txt", FileStatus::Modified, FileStatus::Modified),
            ],
            ..Default::default()
        };
        finish_git(
            service_result(new_repo_state),
            "finish unstaged hunk operation",
            &mut app,
        )
        .expect("finish unstaged hunk operation");

        assert_eq!(
            app.app_state
                .ui_state
                .file_screen_state
                .file_select
                .selected_index,
            0
        );
        assert_eq!(
            app.app_state.ui_state.file_screen_state.focus,
            FileScreenFocus::UnstagedHunks
        );
    }

    #[test]
    fn finish_git_keeps_existing_unstaged_focus_when_hunks_remain() {
        let mut app = create_test_app();
        app.app_state.ui_state.current_screen = Screen::File;
        app.app_state.repo_state.files = vec![
            git_file("other.txt", FileStatus::Modified, FileStatus::Modified),
            git_file("modified.txt", FileStatus::Modified, FileStatus::Modified),
        ];
        app.app_state
            .ui_state
            .file_screen_state
            .file_select
            .selected_index = 1;
        app.app_state
            .ui_state
            .file_screen_state
            .unstaged_cursor
            .selected_index = 3;
        app.app_state
            .ui_state
            .file_screen_state
            .unstaged_cursor
            .scroll_offset = 2;
        app.app_state.ui_state.file_screen_state.pending_hunk_focus = Some(pending_hunk_focus(
            "modified.txt",
            FileScreenFocus::UnstagedHunks,
            FileScreenFocus::StagedHunks,
            false,
        ));

        finish_git(
            service_result(RepositoryState {
                files: vec![
                    git_file("modified.txt", FileStatus::Modified, FileStatus::Modified),
                    git_file("other.txt", FileStatus::Modified, FileStatus::Modified),
                ],
                ..Default::default()
            }),
            "finish partial stage",
            &mut app,
        )
        .expect("finish partial stage");

        assert_eq!(
            app.app_state.ui_state.file_screen_state.focus,
            FileScreenFocus::UnstagedHunks
        );
        assert_eq!(
            app.app_state
                .ui_state
                .file_screen_state
                .unstaged_cursor
                .selected_index,
            0
        );
        assert_eq!(
            app.app_state
                .ui_state
                .file_screen_state
                .unstaged_cursor
                .scroll_offset,
            0
        );
    }

    #[test]
    fn finish_git_moves_existing_unstaged_focus_when_hunks_are_exhausted() {
        let mut app = create_test_app();
        app.app_state.ui_state.current_screen = Screen::File;
        app.app_state.repo_state.files = vec![git_file(
            "modified.txt",
            FileStatus::Modified,
            FileStatus::Modified,
        )];
        app.app_state.ui_state.file_screen_state.pending_hunk_focus = Some(pending_hunk_focus(
            "modified.txt",
            FileScreenFocus::UnstagedHunks,
            FileScreenFocus::StagedHunks,
            false,
        ));

        finish_git(
            service_result(RepositoryState {
                files: vec![git_file(
                    "modified.txt",
                    FileStatus::Modified,
                    FileStatus::Unmodified,
                )],
                ..Default::default()
            }),
            "finish final stage",
            &mut app,
        )
        .expect("finish final stage");

        assert_eq!(
            app.app_state.ui_state.file_screen_state.focus,
            FileScreenFocus::StagedHunks
        );
    }

    #[test]
    fn finish_git_keeps_existing_staged_focus_when_hunks_remain() {
        let mut app = create_test_app();
        app.app_state.ui_state.current_screen = Screen::File;
        app.app_state.repo_state.files = vec![git_file(
            "modified.txt",
            FileStatus::Modified,
            FileStatus::Modified,
        )];
        app.app_state
            .ui_state
            .file_screen_state
            .staged_cursor
            .selected_index = 2;
        app.app_state
            .ui_state
            .file_screen_state
            .staged_cursor
            .scroll_offset = 1;
        app.app_state.ui_state.file_screen_state.pending_hunk_focus = Some(pending_hunk_focus(
            "modified.txt",
            FileScreenFocus::StagedHunks,
            FileScreenFocus::UnstagedHunks,
            false,
        ));

        finish_git(
            service_result(RepositoryState {
                files: vec![git_file(
                    "modified.txt",
                    FileStatus::Modified,
                    FileStatus::Modified,
                )],
                ..Default::default()
            }),
            "finish partial unstage",
            &mut app,
        )
        .expect("finish partial unstage");

        assert_eq!(
            app.app_state.ui_state.file_screen_state.focus,
            FileScreenFocus::StagedHunks
        );
        assert_eq!(
            app.app_state
                .ui_state
                .file_screen_state
                .staged_cursor
                .selected_index,
            0
        );
        assert_eq!(
            app.app_state
                .ui_state
                .file_screen_state
                .staged_cursor
                .scroll_offset,
            0
        );
    }

    #[test]
    fn finish_git_moves_existing_staged_focus_when_hunks_are_exhausted() {
        let mut app = create_test_app();
        app.app_state.ui_state.current_screen = Screen::File;
        app.app_state.repo_state.files = vec![git_file(
            "modified.txt",
            FileStatus::Modified,
            FileStatus::Modified,
        )];
        app.app_state.ui_state.file_screen_state.pending_hunk_focus = Some(pending_hunk_focus(
            "modified.txt",
            FileScreenFocus::StagedHunks,
            FileScreenFocus::UnstagedHunks,
            false,
        ));

        finish_git(
            service_result(RepositoryState {
                files: vec![git_file(
                    "modified.txt",
                    FileStatus::Unmodified,
                    FileStatus::Modified,
                )],
                ..Default::default()
            }),
            "finish final unstage",
            &mut app,
        )
        .expect("finish final unstage");

        assert_eq!(
            app.app_state.ui_state.file_screen_state.focus,
            FileScreenFocus::UnstagedHunks
        );
    }

    #[test]
    fn test_branch_delete_dialog_open_and_toggle() {
        let mut app = create_test_app();
        app.app_state.ui_state.current_screen = Screen::Branch;
        app.app_state.repo_state.branches = vec![
            crate::git::model::Branch {
                name: "main".to_string(),
                commit_hash: "0000000".to_string(),
                branch_type: crate::git::model::BranchType::Local,
                is_head: true,
            },
            crate::git::model::Branch {
                name: "feature/test".to_string(),
                commit_hash: "1111111".to_string(),
                branch_type: crate::git::model::BranchType::Local,
                is_head: false,
            },
        ];

        // 1. HEADブランチを選択してOpenBranchDeleteDialog -> 開かずログが出る
        app.app_state
            .ui_state
            .branch_screen_state
            .selection
            .selected_index = 0;
        let _ = update(Message::OpenBranchDeleteDialog, &mut app);
        assert!(app.app_state.ui_state.dialog.is_none());
        assert_eq!(app.app_state.ui_state.operation_log.len(), 1);
        assert_eq!(
            app.app_state.ui_state.operation_log[0].kind(),
            OperationLogKind::Alert
        );

        // 2. 非HEADブランチを選択してOpenBranchDeleteDialog -> Dialog::BranchDelete が開く
        app.app_state
            .ui_state
            .branch_screen_state
            .selection
            .selected_index = 1;
        let _ = update(Message::OpenBranchDeleteDialog, &mut app);
        assert!(matches!(
            app.app_state.ui_state.dialog,
            Some(Dialog::BranchDelete(BranchDeleteDialogState {
                ref branch_name,
                selected_option: BranchDeleteOption::Normal,
            })) if branch_name == "feature/test"
        ));

        // 3. ToggleBranchDeleteOption -> Force に切り替わる
        let _ = update(Message::ToggleBranchDeleteOption, &mut app);
        assert!(matches!(
            app.app_state.ui_state.dialog,
            Some(Dialog::BranchDelete(BranchDeleteDialogState {
                selected_option: BranchDeleteOption::Force,
                ..
            }))
        ));

        // 4. もう一度トグル -> Normal に戻る
        let _ = update(Message::ToggleBranchDeleteOption, &mut app);
        assert!(matches!(
            app.app_state.ui_state.dialog,
            Some(Dialog::BranchDelete(BranchDeleteDialogState {
                selected_option: BranchDeleteOption::Normal,
                ..
            }))
        ));

        // 5. ConfirmDeleteBranch -> 実行中
        let _ = update(Message::ConfirmDeleteBranch, &mut app);
        assert!(app.app_state.ui_state.has_process());
    }

    #[test]
    fn test_help_dialog_open_scroll_and_close() {
        let mut app = create_test_app();

        // Helpダイアログを開く
        let res = update(Message::OpenHelpDialog, &mut app).expect("open help dialog");
        assert!(res);
        let total = match &app.app_state.ui_state.dialog {
            Some(Dialog::Help(state)) => {
                assert_eq!(state.scroll.selected_index, 0);
                assert!(state.total_lines > 10);
                state.total_lines
            }
            _ => panic!("Dialog::Help should be open"),
        };

        // 1行下へ・1行上へ
        update(Message::SelectNext, &mut app).expect("select next");
        if let Some(Dialog::Help(state)) = &app.app_state.ui_state.dialog {
            assert_eq!(state.scroll.selected_index, 1);
        } else {
            panic!("Dialog::Help should be open");
        }

        update(Message::SelectPrev, &mut app).expect("select prev");
        if let Some(Dialog::Help(state)) = &app.app_state.ui_state.dialog {
            assert_eq!(state.scroll.selected_index, 0);
        } else {
            panic!("Dialog::Help should be open");
        }

        // 10行ジャンプ下・上
        update(Message::JumpDown, &mut app).expect("jump down");
        if let Some(Dialog::Help(state)) = &app.app_state.ui_state.dialog {
            assert_eq!(state.scroll.selected_index, 10.min(total - 1));
        } else {
            panic!("Dialog::Help should be open");
        }

        update(Message::JumpUp, &mut app).expect("jump up");
        if let Some(Dialog::Help(state)) = &app.app_state.ui_state.dialog {
            assert_eq!(state.scroll.selected_index, 0);
        } else {
            panic!("Dialog::Help should be open");
        }

        // 閉じる
        update(Message::CloseDialog, &mut app).expect("close dialog");
        assert!(app.app_state.ui_state.dialog.is_none());
    }
}

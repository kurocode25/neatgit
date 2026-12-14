//! ブランチ画面のUpdate機能を担当するモジュール

use super::*;

/// Cherry Pickの準備
pub fn prepare_cherry_pick(app: &mut Application) -> Result<bool> {
    let branch = app
        .app_state
        .repo_state
        .current_branch()
        .ok_or_eyre("failed to get current branch")?;
    let state = &app.app_state.ui_state.branch_screen_state;
    let index = state.detail_selection.selected_index;
    if let Some(commits) = &state.commits {
        let target_commit = commits
            .get(index)
            .ok_or_eyre("failed to get target commit")?;
        let on_confirm = Message::CherryPick {
            hash: target_commit.hash.to_string(),
        };
        let message = format!(
            "Cherry-Pick {} onto {}?",
            &target_commit.hash[..7],
            branch.name
        );
        app.app_state.ui_state.dialog = Some(Dialog::Confirm(ConfirmDialogState {
            message,
            on_confirm,
        }));
    }
    Ok(true)
}

/// Cherry Pick
pub fn cherry_pick(app: &mut Application, hash: String) -> Result<bool> {
    if !app.app_state.ui_state.has_process() {
        let branch = app
            .app_state
            .repo_state
            .current_branch()
            .ok_or_eyre("failed to get current branch")?;
        app.app_state.ui_state.set_active_process(&format!(
            "Cherry-picking {} onto {}",
            &hash[..7],
            branch.name
        ));
        let state = &mut app.app_state.ui_state.branch_screen_state;
        state.mode = Mode::List;
        runner::exec_cherry_pick(
            app.git_service.clone(),
            app.sender.clone(),
            hash,
            &branch.name,
        );
    } else {
        show_has_process_alert(app);
    }
    Ok(true)
}

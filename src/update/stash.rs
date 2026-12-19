//! スタッシュ画面のUpdate機能を担当するモジュール

use color_eyre::eyre::Result;

use super::*;
use crate::{app::Application, git::runner};

/// スタッシュセーブ
pub fn save(app: &mut Application) -> Result<bool> {
    if !app.app_state.ui_state.has_process() {
        let state = &mut app.app_state.ui_state.stash_screen_state;
        let message = state.save_message.take();
        runner::exec_stash_save(app.git_service.clone(), app.sender.clone(), message);
    } else {
        show_has_process_alert(app);
    }
    Ok(true)
}

/// Apply, Pop, Dropの処理を扱う
pub fn handle_stash_ope(app: &mut Application, operation: Operation) -> Result<bool> {
    let stashes = &app.app_state.repo_state.stashes;
    let state = &app.app_state.ui_state.stash_screen_state;
    let index = state.selection.selected_index;
    let stash = stashes
        .get(index)
        .ok_or_eyre("failed to get target stash")?;
    if !app.app_state.ui_state.has_process() {
        match operation {
            Operation::StashApply => {
                runner::exec_stash_apply(
                    app.git_service.clone(),
                    app.sender.clone(),
                    stash.id.clone(),
                );
            }
            Operation::StashPop => {
                runner::exec_stash_pop(
                    app.git_service.clone(),
                    app.sender.clone(),
                    stash.id.clone(),
                );
            }
            Operation::StashDrop => {
                runner::exec_stash_drop(
                    app.git_service.clone(),
                    app.sender.clone(),
                    stash.id.clone(),
                );
            }
            _ => {}
        }
    } else {
        show_has_process_alert(app);
    }
    Ok(true)
}

pub fn prepare_stash_save(app: &mut Application) -> Result<bool> {
    let repo_state = &app.app_state.repo_state;
    let ui_state = &mut app.app_state.ui_state;
    let on_confirm = Message::StashSave;
    let message = "Stash all current changes?".to_string();
    if !repo_state.files.is_empty() {
        ui_state.dialog = Some(Dialog::Confirm(ConfirmDialogState {
            message,
            on_confirm,
        }));
    }
    Ok(true)
}

/// Apply, Pop, Dropの処理の準備
pub fn prepare_ope(app: &mut Application, operation: Operation) -> Result<bool> {
    let ui_state = &mut app.app_state.ui_state;
    let screen_state = &ui_state.stash_screen_state;
    let index = screen_state.selection.selected_index;
    let stashes = &app.app_state.repo_state.stashes;
    let stash = stashes.get(index).ok_or_eyre("failed get target stash")?;
    let msg_verb = match operation {
        Operation::StashApply => "Apply",
        Operation::StashDrop => "Drop",
        Operation::StashPop => "Pop",
        _ => "",
    };
    let message = format!("{} {}?", msg_verb, stash.id);
    let on_confirm = match operation {
        Operation::StashApply => Message::StashApply,
        Operation::StashDrop => Message::StashDrop,
        Operation::StashPop => Message::StashPop,
        _ => Message::None,
    };
    ui_state.dialog = Some(Dialog::Confirm(ConfirmDialogState {
        message,
        on_confirm,
    }));
    Ok(true)
}

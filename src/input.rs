//! ユーザーからのインプットに関するモジュール
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui_textarea::TextArea;

use crate::{
    message::{Message, Operation},
    ui::model::{
        BranchCreateDialogState, BranchDeleteDialogState, BranchMergeDialogState,
        CombineCommitDialogState, CombineMode, CommandDialogState, CommitDialogState, Dialog,
        FileScreenFocus, Mode, PushConfirmDialogState, Screen, SelectRemoteBranchDialogState,
        SelectRemoteDialogState, UiState,
        tag::{TagScreenMode, TagScreenState},
    },
};

/// 各画面ごとのEventをMessageに変換
/// UiStateの状態は読み込みだけで更新はしない。
pub fn event_to_message(event: &Event, ui: &UiState) -> Message {
    // ダイアログありの場合、グローバルキーはESCのみ
    // スクリーン状態ではグローバルは1~4, q, P, L, F, :
    match event {
        Event::Key(e) if e.kind == KeyEventKind::Press => handle_key_event(e, ui),
        Event::Resize(w, h) => Message::Resize(*w, *h),
        _ => Message::None,
    }
}

/// キーイベントの設定
fn handle_key_event(event: &KeyEvent, ui: &UiState) -> Message {
    if let Some(dialog) = &ui.dialog {
        // ダイアログ共通のイベント (Escキーなど)
        if let Some(msg) = handle_dialog_common_event(event) {
            return msg;
        }

        // Loading (Progress) ダイアログ実行中は終了・ダイアログキャンセルの操作以外を抑止
        if matches!(dialog, Dialog::Progress(_)) {
            return Message::None;
        }

        // 各ダイアログ固有のキーバインド
        match dialog {
            Dialog::CommandPalette { state, textarea } => {
                handle_command_palette_event(event, state, textarea)
            }
            Dialog::Commit { state, textarea } => {
                handle_commit_dialog_event(event, state, textarea)
            }
            Dialog::BranchCreate { state, textarea } => {
                handle_branch_create_dialog_event(event, state, textarea)
            }
            Dialog::BranchDelete(state) => handle_branch_delete_dialog_event(event, state),
            Dialog::Progress(_) => Message::None,
            Dialog::BranchMerge(state) => handle_branch_merge_dialog_event(event, state),
            Dialog::Confirm(_state) => handle_confirm_dialog_event(event),
            Dialog::PushConfirm(state) => handle_push_confirm_dialog_event(event, state),
            Dialog::ResetConfirm(_) => handle_reset_confirm_dialog_event(event),
            Dialog::RevertConfirmDialog(_) => handle_revert_confirm_dialog_event(event),
            Dialog::CombineCommitDialog(state) => handle_combine_dialog_event(event, state),
            Dialog::SelectRemoteDialog(state) => handle_select_remote_dialog(event, state),
            Dialog::SelectRemoteBranchDialog(state) => {
                handle_select_remote_branch_dialog(event, state)
            }
            Dialog::Help(_) => handle_help_dialog_event(event),
        }
    } else {
        // グローバルキーバインド (q, 1~4, ?, :, F, R)
        if let Some(msg) = handle_global_evnet(event) {
            return msg;
        }

        // 各スクリーンのキーバインド
        match &ui.current_screen {
            Screen::Log => handle_log_screen_event(event, &ui.log_screen_state),
            Screen::File => handle_file_screen_event(event, &ui.file_screen_state),
            Screen::Branch => handle_branch_screen_event(event, &ui.branch_screen_state),
            Screen::Tag => handle_tag_screen_event(event, &ui.tag_screen_state),
            Screen::Stash => handle_stash_screen_event(event, &ui.stash_screen_state),
        }
    }
}

/// グローバルキーバインドを定義
fn handle_global_evnet(event: &KeyEvent) -> Option<Message> {
    match event.code {
        KeyCode::Char('q') => Some(Message::Quit),
        KeyCode::Char('F') => Some(Message::Fetch),
        KeyCode::Char('P') => Some(Message::PreparePush),
        KeyCode::Char('L') => Some(Message::Pull),
        KeyCode::Char('R') => Some(Message::Reload),
        KeyCode::Char(':') => Some(Message::OpenCommandPalette),
        KeyCode::Char('?') => Some(Message::OpenHelpDialog), // ヘルプ/コマンドパレット
        KeyCode::Char('1') => Some(Message::NavigateTo(Screen::Log)),
        KeyCode::Char('2') => Some(Message::NavigateTo(Screen::File)),
        KeyCode::Char('3') => Some(Message::NavigateTo(Screen::Branch)),
        KeyCode::Char('4') => Some(Message::NavigateTo(Screen::Tag)),
        KeyCode::Char('5') => Some(Message::NavigateTo(Screen::Stash)),
        KeyCode::Tab => Some(Message::NextScreen),
        KeyCode::BackTab => Some(Message::PrevScreen),
        _ => None,
    }
}

/// ダイアログの共通イベント
fn handle_dialog_common_event(event: &KeyEvent) -> Option<Message> {
    match event.code {
        KeyCode::Esc => Some(Message::CloseDialog),
        _ => None,
    }
}

/// コマンドパレットのキーバインドを定義
fn handle_command_palette_event(
    key: &KeyEvent,
    _dialog: &CommandDialogState,
    textarea: &TextArea,
) -> Message {
    match key.code {
        KeyCode::Enter => {
            let Some(command) = textarea.lines().first() else {
                return Message::None;
            };
            Message::PrepareExecCommand(command.to_string())
        }
        _ => Message::UpdateTextArea(*key),
    }
}

/// Commit Dialogのキーバインドを定義
fn handle_commit_dialog_event(
    event: &KeyEvent,
    state: &CommitDialogState,
    textarea: &TextArea,
) -> Message {
    match event.code {
        KeyCode::Char('s') => {
            if event.modifiers.contains(KeyModifiers::CONTROL) {
                match state.operation {
                    Operation::Commit => Message::Commit(textarea.lines().join("\n")),
                    Operation::Amend => Message::Amend(textarea.lines().join("\n")),
                    Operation::RebaseSquash => Message::Combine(CombineMode::Squash),
                    _ => Message::None,
                }
            } else {
                Message::UpdateTextArea(*event)
            }
        }
        _ => Message::UpdateTextArea(*event),
    }
}

/// Branch Create Dialogのキーバインドを定義
fn handle_branch_create_dialog_event(
    event: &KeyEvent,
    _state: &BranchCreateDialogState,
    textarea: &TextArea,
) -> Message {
    match event.code {
        KeyCode::Enter => {
            if let Some(branch) = textarea.lines().first() {
                Message::CreateBranch(branch.to_string())
            } else {
                Message::None
            }
        }
        _ => Message::UpdateTextArea(*event),
    }
}

/// Branch Delete Dialogのキーバインドを定義
fn handle_branch_delete_dialog_event(
    event: &KeyEvent,
    _state: &BranchDeleteDialogState,
) -> Message {
    match event.code {
        KeyCode::Up | KeyCode::Down | KeyCode::Char('k') | KeyCode::Char('j') | KeyCode::Tab => {
            Message::ToggleBranchDeleteOption
        }
        KeyCode::Enter => Message::ConfirmDeleteBranch,
        _ => Message::None,
    }
}

/// Branch Merge Dialogのキーバインドを定義
fn handle_branch_merge_dialog_event(event: &KeyEvent, state: &BranchMergeDialogState) -> Message {
    match event.code {
        KeyCode::Down | KeyCode::Char('j') => Message::SelectNext,
        KeyCode::Up | KeyCode::Char('k') => Message::SelectPrev,
        KeyCode::Enter => Message::Merge(state.branch_name.clone()),
        _ => Message::None,
    }
}

/// プッシュ確認ダイアログのキーバインドを定義
fn handle_push_confirm_dialog_event(event: &KeyEvent, _state: &PushConfirmDialogState) -> Message {
    match event.code {
        KeyCode::Enter => Message::PushConfrimDialogAccepted,
        _ => Message::None,
    }
}

/// リセット確認ダイアログのキーバインドを定義
fn handle_reset_confirm_dialog_event(event: &KeyEvent) -> Message {
    match event.code {
        KeyCode::Down | KeyCode::Char('j') => Message::SelectNext,
        KeyCode::Up | KeyCode::Char('k') => Message::SelectPrev,
        KeyCode::Enter => Message::Reset,
        _ => Message::None,
    }
}

fn handle_revert_confirm_dialog_event(event: &KeyEvent) -> Message {
    match event.code {
        KeyCode::Down | KeyCode::Char('j') => Message::SelectNext,
        KeyCode::Up | KeyCode::Char('k') => Message::SelectPrev,
        KeyCode::Enter => Message::Revert,
        _ => Message::None,
    }
}

fn handle_combine_dialog_event(event: &KeyEvent, state: &CombineCommitDialogState) -> Message {
    match event.code {
        KeyCode::Down | KeyCode::Char('j') => Message::SelectNext,
        KeyCode::Up | KeyCode::Char('k') => Message::SelectPrev,
        KeyCode::Enter => match state.mode.selected_index {
            0 => Message::OpenCommitDialog(Operation::RebaseSquash),
            1 => Message::Combine(CombineMode::Fixup),
            _ => Message::None,
        },
        _ => Message::None,
    }
}

fn handle_select_remote_dialog(key: &KeyEvent, _state: &SelectRemoteDialogState) -> Message {
    match key.code {
        KeyCode::Enter => Message::RemoteSelected,
        KeyCode::Down | KeyCode::Char('j') => Message::SelectNext,
        KeyCode::Up | KeyCode::Char('k') => Message::SelectPrev,
        _ => Message::None,
    }
}

fn handle_select_remote_branch_dialog(
    key: &KeyEvent,
    _state: &SelectRemoteBranchDialogState,
) -> Message {
    match key.code {
        KeyCode::Enter => Message::RemoteBranchSelected,
        KeyCode::Down | KeyCode::Char('j') => Message::SelectNext,
        KeyCode::Up | KeyCode::Char('k') => Message::SelectPrev,
        _ => Message::None,
    }
}

/// 確認ダイアログのキーバインドを定義
fn handle_confirm_dialog_event(event: &KeyEvent) -> Message {
    match event.code {
        KeyCode::Enter => Message::ConfrimDialogAccepted,
        _ => Message::None,
    }
}

/// Helpダイアログのキーバインドを定義
fn handle_help_dialog_event(event: &KeyEvent) -> Message {
    match event.code {
        KeyCode::Char('?') | KeyCode::Char('q') => Message::CloseDialog,
        KeyCode::Down | KeyCode::Char('j') => Message::SelectNext,
        KeyCode::Up | KeyCode::Char('k') => Message::SelectPrev,
        KeyCode::PageDown => Message::JumpDown,
        KeyCode::PageUp => Message::JumpUp,
        KeyCode::Char('d') if event.modifiers.contains(KeyModifiers::CONTROL) => Message::JumpDown,
        KeyCode::Char('u') if event.modifiers.contains(KeyModifiers::CONTROL) => Message::JumpUp,
        _ => Message::None,
    }
}

/// ログスクリーンイベントの操作
fn handle_log_screen_event(event: &KeyEvent, state: &crate::ui::model::LogScreenState) -> Message {
    match state.mode {
        Mode::List => match event.code {
            KeyCode::Down => {
                if event.modifiers.contains(KeyModifiers::SHIFT) {
                    Message::MultiSelectNext
                } else {
                    Message::SelectNext
                }
            }
            KeyCode::Up => {
                if event.modifiers.contains(KeyModifiers::SHIFT) {
                    Message::MultiSelectPrev
                } else {
                    Message::SelectPrev
                }
            }
            KeyCode::Char('j') => Message::SelectNext,
            KeyCode::Char('k') => Message::SelectPrev,
            KeyCode::Char('J') => Message::MultiSelectNext,
            KeyCode::Char('K') => Message::MultiSelectPrev,
            KeyCode::Enter => Message::CommitSelected,
            KeyCode::Char('r') => Message::PrepareReset,
            KeyCode::Char('v') => Message::PrepareRevert,
            KeyCode::Char('e') => Message::OpenCommitDialog(Operation::Amend),
            KeyCode::Char('u') => {
                if event.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpUp
                } else {
                    Message::None
                }
            }
            KeyCode::Char('d') => {
                if event.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpDown
                } else {
                    Message::None
                }
            }
            KeyCode::PageUp => Message::JumpUp,
            KeyCode::PageDown => Message::JumpDown,
            _ => Message::None,
        },
        Mode::Detail => match event.code {
            KeyCode::Esc => Message::DetailClosed,
            KeyCode::Down => Message::SelectNext,
            KeyCode::Char('j') => Message::SelectNext,
            KeyCode::Up => Message::SelectPrev,
            KeyCode::Char('k') => Message::SelectPrev,
            KeyCode::Char('u') => {
                if event.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpUp
                } else {
                    Message::None
                }
            }
            KeyCode::Char('d') => {
                if event.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpDown
                } else {
                    Message::None
                }
            }
            KeyCode::PageUp => Message::JumpUp,
            KeyCode::PageDown => Message::JumpDown,
            _ => Message::None,
        },
        Mode::MultiSelect => match event.code {
            KeyCode::Char('J') => Message::MultiSelectNext,
            KeyCode::Char('K') => Message::MultiSelectPrev,
            KeyCode::Char('c') => Message::PrepareCombine,
            KeyCode::Esc => Message::ExitMultiSelectMode,
            KeyCode::Down => {
                if event.modifiers.contains(KeyModifiers::SHIFT) {
                    Message::MultiSelectNext
                } else {
                    Message::None
                }
            }
            KeyCode::Up => {
                if event.modifiers.contains(KeyModifiers::SHIFT) {
                    Message::MultiSelectPrev
                } else {
                    Message::None
                }
            }
            _ => Message::None,
        },
    }
}

/// タグスクリーンの操作
fn handle_tag_screen_event(key: &KeyEvent, state: &TagScreenState) -> Message {
    match state.mode {
        TagScreenMode::List => match key.code {
            KeyCode::Up | KeyCode::Char('k') => Message::SelectPrev,
            KeyCode::Down | KeyCode::Char('j') => Message::SelectNext,
            KeyCode::Enter => Message::TagSelected,
            _ => Message::None,
        },

        TagScreenMode::TagDetail => match key.code {
            KeyCode::Esc => Message::DetailClosed,
            _ => Message::None,
        },
        _ => Message::None,
    }
}

/// ブランチスクリーンの操作
fn handle_branch_screen_event(
    key: &KeyEvent,
    state: &crate::ui::model::BranchScreenState,
) -> Message {
    match state.mode {
        Mode::List => match key.code {
            KeyCode::Down => Message::SelectNext,
            KeyCode::Char('j') => Message::SelectNext,
            KeyCode::Up => Message::SelectPrev,
            KeyCode::Char('k') => Message::SelectPrev,
            KeyCode::Enter => Message::BranchSelected,
            KeyCode::Char('s') => Message::Switch,
            KeyCode::Char('n') => Message::OpenBranchCreateDialog,
            KeyCode::Char('m') => Message::OpenMergeDialog,
            KeyCode::Char('b') => Message::PrepareRebase,
            KeyCode::Char('u') => {
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpUp
                } else {
                    Message::None
                }
            }
            KeyCode::Char('d') => {
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpDown
                } else {
                    Message::OpenBranchDeleteDialog
                }
            }
            KeyCode::PageUp => Message::JumpUp,
            KeyCode::PageDown => Message::JumpDown,
            _ => Message::None,
        },
        Mode::Detail => match key.code {
            KeyCode::Down => Message::SelectNext,
            KeyCode::Char('j') => Message::SelectNext,
            KeyCode::Up => Message::SelectPrev,
            KeyCode::Char('k') => Message::SelectPrev,
            KeyCode::Esc => Message::DetailClosed,
            KeyCode::Char('u') => {
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpUp
                } else {
                    Message::None
                }
            }
            KeyCode::Char('d') => {
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpDown
                } else {
                    Message::None
                }
            }
            KeyCode::PageUp => Message::JumpUp,
            KeyCode::PageDown => Message::JumpDown,
            KeyCode::Char('c') => Message::PrepareCherryPick,
            _ => Message::None,
        },
        _ => Message::None,
    }
}

/// スタッシュスクリーンの操作
fn handle_stash_screen_event(
    key: &KeyEvent,
    state: &crate::ui::model::StashScreenState,
) -> Message {
    match state.mode {
        Mode::List => match key.code {
            KeyCode::Char('j') => Message::SelectNext,
            KeyCode::Char('k') => Message::SelectPrev,
            KeyCode::Enter => Message::StashSelected,
            KeyCode::PageUp => Message::JumpUp,
            KeyCode::PageDown => Message::JumpDown,
            KeyCode::Char('p') => Message::PrepareStashPop,
            KeyCode::Char('a') => Message::PrepareStashApply,
            KeyCode::Char('u') => {
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpUp
                } else {
                    Message::None
                }
            }
            KeyCode::Char('d') => {
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpDown
                } else {
                    Message::PrepareStashDrop
                }
            }
            _ => Message::None,
        },
        Mode::Detail => match key.code {
            KeyCode::Esc => Message::DetailClosed,
            KeyCode::Char('j') => Message::SelectNext,
            KeyCode::Char('k') => Message::SelectPrev,
            KeyCode::PageUp => Message::JumpUp,
            KeyCode::PageDown => Message::JumpDown,
            KeyCode::Char('u') => {
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpUp
                } else {
                    Message::None
                }
            }
            KeyCode::Char('d') => {
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpDown
                } else {
                    Message::None
                }
            }
            _ => Message::None,
        },
        _ => Message::None,
    }
}

/// ファイルスクリーンの操作
fn handle_file_screen_event(
    event: &KeyEvent,
    state: &crate::ui::model::FileScreenState,
) -> Message {
    match state.focus {
        FileScreenFocus::Files => match event.code {
            KeyCode::Up => Message::SelectPrev,
            KeyCode::Down => Message::SelectNext,
            KeyCode::Char('k') => Message::SelectPrev,
            KeyCode::Char('j') => Message::SelectNext,
            KeyCode::PageUp => Message::JumpUp,
            KeyCode::PageDown => Message::JumpDown,
            KeyCode::Enter => Message::FileSelected,
            KeyCode::Char('s') => Message::PrepareStashSave,
            KeyCode::Char('c') => Message::OpenCommitDialog(Operation::Commit),
            KeyCode::Char('!') => Message::PrepareDiscardFile,
            KeyCode::Char('u') => {
                if event.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpUp
                } else {
                    Message::ToggleStage
                }
            }
            KeyCode::Char('d') => {
                if event.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpDown
                } else {
                    Message::None
                }
            }
            _ => Message::None,
        },
        FileScreenFocus::StagedHunks => match event.code {
            KeyCode::Esc => Message::SelectionCleared,
            KeyCode::Up => Message::SelectPrev,
            KeyCode::Down => Message::SelectNext,
            KeyCode::Char('k') => Message::SelectPrev,
            KeyCode::Char('j') => Message::SelectNext,
            KeyCode::PageUp => Message::JumpUp,
            KeyCode::PageDown => Message::JumpDown,
            KeyCode::Char('u') => {
                if event.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpUp
                } else {
                    Message::ToggleStage
                }
            }
            KeyCode::Char('d') => {
                if event.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpDown
                } else {
                    Message::None
                }
            }
            KeyCode::Char('h') => {
                if event.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::FocusLeft
                } else {
                    Message::None
                }
            }
            _ => Message::None,
        },
        FileScreenFocus::UnstagedHunks => match event.code {
            KeyCode::Esc => Message::SelectionCleared,
            KeyCode::Up => Message::SelectPrev,
            KeyCode::Down => Message::SelectNext,
            KeyCode::Char('k') => Message::SelectPrev,
            KeyCode::Char('j') => Message::SelectNext,
            KeyCode::PageUp => Message::JumpUp,
            KeyCode::PageDown => Message::JumpDown,
            KeyCode::Char('u') => {
                if event.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpUp
                } else {
                    Message::ToggleStage
                }
            }
            KeyCode::Char('d') => {
                if event.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::JumpDown
                } else {
                    Message::None
                }
            }
            KeyCode::Char('l') => {
                if event.modifiers.contains(KeyModifiers::CONTROL) {
                    Message::FocusRight
                } else {
                    Message::None
                }
            }
            KeyCode::Char('!') => Message::PrepareDiscardHunk,
            _ => Message::None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyEventKind, KeyEventState, KeyModifiers};

    fn make_key_event(code: KeyCode) -> Event {
        Event::Key(KeyEvent {
            code,
            modifiers: KeyModifiers::empty(),
            kind: KeyEventKind::Press,
            state: KeyEventState::empty(),
        })
    }

    #[test]
    fn test_event_to_message_global_keys() {
        let ui = UiState::default();

        let event_q = make_key_event(KeyCode::Char('q'));
        assert!(matches!(event_to_message(&event_q, &ui), Message::Quit));

        let event_1 = make_key_event(KeyCode::Char('1'));
        assert!(matches!(
            event_to_message(&event_1, &ui),
            Message::NavigateTo(Screen::Log)
        ));

        let event_2 = make_key_event(KeyCode::Char('2'));
        assert!(matches!(
            event_to_message(&event_2, &ui),
            Message::NavigateTo(Screen::File)
        ));
    }

    #[test]
    fn test_event_to_message_dialog_and_progress_lock() {
        let mut ui = UiState::default();

        // コマンドパレットダイアログ中
        ui.dialog = Some(Dialog::CommandPalette {
            state: CommandDialogState::default(),
            textarea: TextArea::default(),
        });
        let event_esc = make_key_event(KeyCode::Esc);
        assert!(matches!(
            event_to_message(&event_esc, &ui),
            Message::CloseDialog
        ));

        // Progress (Loading) ダイアログ中: Esc以外のキーは Message::None に抑止されること
        ui.dialog = Some(Dialog::Progress(Default::default()));
        let event_1 = make_key_event(KeyCode::Char('1'));
        assert!(matches!(event_to_message(&event_1, &ui), Message::None));

        // EscキーはProgress中でもダイアログキャンセル（CloseDialog）できること
        assert!(matches!(
            event_to_message(&event_esc, &ui),
            Message::CloseDialog
        ));
    }

    #[test]
    fn test_event_to_message_branch_screen_delete() {
        let mut ui = UiState::default();
        ui.current_screen = Screen::Branch;

        let event_d = make_key_event(KeyCode::Char('d'));
        assert!(matches!(
            event_to_message(&event_d, &ui),
            Message::OpenBranchDeleteDialog
        ));
    }

    #[test]
    fn test_event_to_message_branch_delete_dialog() {
        let mut ui = UiState::default();
        ui.dialog = Some(Dialog::BranchDelete(BranchDeleteDialogState::new(
            "feature/test",
        )));

        let event_j = make_key_event(KeyCode::Char('j'));
        assert!(matches!(
            event_to_message(&event_j, &ui),
            Message::ToggleBranchDeleteOption
        ));

        let event_k = make_key_event(KeyCode::Char('k'));
        assert!(matches!(
            event_to_message(&event_k, &ui),
            Message::ToggleBranchDeleteOption
        ));

        let event_down = make_key_event(KeyCode::Down);
        assert!(matches!(
            event_to_message(&event_down, &ui),
            Message::ToggleBranchDeleteOption
        ));

        let event_enter = make_key_event(KeyCode::Enter);
        assert!(matches!(
            event_to_message(&event_enter, &ui),
            Message::ConfirmDeleteBranch
        ));

        let event_esc = make_key_event(KeyCode::Esc);
        assert!(matches!(
            event_to_message(&event_esc, &ui),
            Message::CloseDialog
        ));
    }

    #[test]
    fn test_event_to_message_help_dialog() {
        let mut ui = UiState::default();

        // 通常時に '?' を押すと OpenHelpDialog が返ること
        let event_help = make_key_event(KeyCode::Char('?'));
        assert!(matches!(
            event_to_message(&event_help, &ui),
            Message::OpenHelpDialog
        ));

        // Helpダイアログ表示中のキーバインド
        ui.dialog = Some(Dialog::Help(Default::default()));

        assert!(matches!(
            event_to_message(&make_key_event(KeyCode::Char('j')), &ui),
            Message::SelectNext
        ));
        assert!(matches!(
            event_to_message(&make_key_event(KeyCode::Down), &ui),
            Message::SelectNext
        ));
        assert!(matches!(
            event_to_message(&make_key_event(KeyCode::Char('k')), &ui),
            Message::SelectPrev
        ));
        assert!(matches!(
            event_to_message(&make_key_event(KeyCode::Up), &ui),
            Message::SelectPrev
        ));
        assert!(matches!(
            event_to_message(&make_key_event(KeyCode::PageDown), &ui),
            Message::JumpDown
        ));
        assert!(matches!(
            event_to_message(&make_key_event(KeyCode::PageUp), &ui),
            Message::JumpUp
        ));
        let ctrl_d = Event::Key(KeyEvent {
            code: KeyCode::Char('d'),
            modifiers: KeyModifiers::CONTROL,
            kind: KeyEventKind::Press,
            state: KeyEventState::empty(),
        });
        assert!(matches!(event_to_message(&ctrl_d, &ui), Message::JumpDown));

        let ctrl_u = Event::Key(KeyEvent {
            code: KeyCode::Char('u'),
            modifiers: KeyModifiers::CONTROL,
            kind: KeyEventKind::Press,
            state: KeyEventState::empty(),
        });
        assert!(matches!(event_to_message(&ctrl_u, &ui), Message::JumpUp));

        assert!(matches!(
            event_to_message(&make_key_event(KeyCode::Char('?')), &ui),
            Message::CloseDialog
        ));
        assert!(matches!(
            event_to_message(&make_key_event(KeyCode::Char('q')), &ui),
            Message::CloseDialog
        ));
        assert!(matches!(
            event_to_message(&make_key_event(KeyCode::Esc), &ui),
            Message::CloseDialog
        ));
    }
}

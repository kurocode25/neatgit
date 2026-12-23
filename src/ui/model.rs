pub mod tag;

use std::path::{Path, PathBuf};

use ratatui::widgets::ListState;
use ratatui_textarea::TextArea;

use crate::{
    git::model::{
        Commit, CommitDetail, DiffFile, FileStatus, GitFile, OperationState, RepositoryState,
    },
    message::{Message, Operation},
    ui::graph::Graph,
};

// UIの状態を保持する構造体
#[derive(Debug, Default)]
pub struct UiState {
    pub current_screen: Screen,
    pub dialog: Option<Dialog>,
    pub log_screen_state: LogScreenState,
    pub file_screen_state: FileScreenState,
    pub branch_screen_state: BranchScreenState,
    pub stash_screen_state: StashScreenState,
    pub tag_screen_state: tag::TagScreenState,
    pub operation_log: Vec<OperationLog>,
    pub summary: RepositorySummary,     // ユーザー表示向けの状態の要約
    pub active_process: Option<String>, // git処理中表示の文言
    pub spinner_frame: usize,
}

impl UiState {
    // 操作ログの追加処理
    pub fn add_log(&mut self, text: impl Into<String>, kind: OperationLogKind) {
        self.operation_log.push(OperationLog::new(text, kind));
    }

    // スピナーのフレームを次に進める
    pub fn frame_next(&mut self) {
        if self.active_process.is_some() {
            self.spinner_frame = (self.spinner_frame + 1) % SPINNER_FRAMES.len();
        }
    }

    // 表示用のメッセージを設定
    pub fn set_active_process(&mut self, message: &str) {
        self.active_process = Some(message.to_owned());
    }

    // 表示用のメッセージを削除
    pub fn remove_active_process(&mut self) {
        self.active_process = None;
    }

    // Git処理中かどうか
    pub fn has_process(&self) -> bool {
        self.active_process.is_some()
    }
}

pub const SPINNER_FRAMES: [&str; 7] = [
    "[    ]", "[=   ]", "[==  ]", "[=== ]", "[ ===]", "[  ==]", "[   =]",
];

pub trait ScreenState {
    fn reset_cursor(&mut self);
}

// 画面内のペイン/領域フォーカス
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Focus {
    #[default]
    Left,
    Right,
}

// 共通のリスト選択・スクロール状態
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ListSelection {
    pub selected_index: usize,
    pub scroll_offset: usize,
}

impl ListSelection {
    pub fn init(&mut self) {
        self.selected_index = 0;
    }

    pub fn select_next(&mut self, item_count: usize) {
        if item_count == 0 {
            self.selected_index = 0;
            self.scroll_offset = 0;
            return;
        }
        if self.selected_index + 1 < item_count {
            self.selected_index += 1;
        }
    }

    pub fn select_prev(&mut self) {
        self.selected_index = self.selected_index.saturating_sub(1);
    }

    pub fn clamp(&mut self, item_count: usize) {
        if item_count == 0 {
            self.selected_index = 0;
            self.scroll_offset = 0;
        } else if self.selected_index >= item_count {
            self.selected_index = item_count - 1;
        }
    }

    pub fn jump_down(&mut self, item_count: usize) {
        if item_count == 0 {
            self.selected_index = 0;
            self.scroll_offset = 0;
            return;
        }
        if self.selected_index + 10 < item_count {
            self.selected_index += 10;
        } else {
            self.selected_index = item_count - 1;
        }
    }

    pub fn jump_up(&mut self) {
        self.selected_index = self.selected_index.saturating_sub(10);
    }
}

// Screen State
#[derive(Debug, Default)]
pub struct LogScreenState {
    pub selection: ListSelection,
    pub mode: Mode,
    pub detail_scroll: ListSelection,
    pub detail_len: usize,
    pub commit_detail: Option<CommitDetail>,
    pub select_from: Option<usize>,
    pub select_to: Option<usize>,
    pub list_state: ListState,
    pub detail_list_state: ListState,
    pub graph_engin: Graph,
}

impl LogScreenState {
    pub fn set_detail_len(&mut self, length: usize) {
        self.detail_len = length;
    }
}

impl ScreenState for LogScreenState {
    fn reset_cursor(&mut self) {
        self.selection.selected_index = 0;
        self.detail_scroll.selected_index = 0;
        self.mode = Mode::List;
    }
}

#[derive(Debug, PartialEq, Default)]
pub enum Mode {
    #[default]
    List,
    Detail,
    MultiSelect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FileScreenFocus {
    #[default]
    Files,
    StagedHunks,
    UnstagedHunks,
}

/// 非同期の Hunk ステージ操作が完了した後に復元する選択とフォーカス情報。
#[derive(Debug)]
pub struct PendingHunkFocus {
    pub path: PathBuf,
    pub source_focus: FileScreenFocus,
    pub target_focus: FileScreenFocus,
    pub is_new_file: bool,
}

#[derive(Debug, Default)]
pub struct FileScreenState {
    pub focus: FileScreenFocus,
    pub file_select: ListSelection,
    pub unstaged_cursor: ListSelection,
    pub staged_cursor: ListSelection,
    pub unstaged_view: Vec<DiffFileView>,
    pub staged_view: Vec<DiffFileView>,
    pub pending_hunk_focus: Option<PendingHunkFocus>,
    pub list_state: ListState,
}

impl FileScreenState {
    pub fn get_selected_unstaged_view(&self, files: &[GitFile]) -> Option<&DiffFileView> {
        let path = &files.get(self.file_select.selected_index)?.path;
        self.unstaged_view
            .iter()
            .find(|view| view.matches_path(path))
    }

    pub fn get_selected_staged_view(&self, files: &[GitFile]) -> Option<&DiffFileView> {
        let path = &files.get(self.file_select.selected_index)?.path;
        self.staged_view.iter().find(|view| view.matches_path(path))
    }
}

impl ScreenState for FileScreenState {
    fn reset_cursor(&mut self) {
        self.file_select.selected_index = 0;
        self.staged_cursor.selected_index = 0;
        self.unstaged_cursor.selected_index = 0;
        self.focus = FileScreenFocus::Files;
    }
}

#[derive(Debug)]
pub struct DiffFileView {
    pub file: DiffFile,
    pub hunks_meta: Vec<HunkMeta>,
}

impl DiffFileView {
    /// 選択行から選択されたHunkのIndexを返す
    pub fn get_selected_hunk(&self, line_num: usize) -> Option<usize> {
        self.hunks_meta
            .iter()
            .find(|hm| hm.is_selected(line_num))
            .map(|hm| hm.index)
    }

    pub fn matches_path(&self, path: &Path) -> bool {
        let name = self
            .file
            .new_name
            .as_deref()
            .or(self.file.old_name.as_deref());

        name == Some(path.to_string_lossy().as_ref())
    }
}

#[derive(Debug)]
pub struct HunkMeta {
    pub index: usize,
    pub start: usize,
    pub end: usize,
}

impl HunkMeta {
    pub fn is_selected(&self, line_num: usize) -> bool {
        self.start <= line_num && self.end > line_num
    }
}

#[derive(Debug, Default)]
pub struct BranchScreenState {
    pub selection: ListSelection,
    pub mode: Mode,
    pub detail_selection: ListSelection,
    pub detail_len: usize,
    pub commits: Option<Vec<Commit>>,
    pub list_state: ListState,
    pub commit_list_state: ListState,
}

impl ScreenState for BranchScreenState {
    fn reset_cursor(&mut self) {
        self.selection.selected_index = 0;
        self.detail_selection.selected_index = 0;
        self.mode = Mode::List;
    }
}

#[derive(Debug, Default)]
pub struct StashScreenState {
    pub selection: ListSelection,
    pub mode: Mode,
    pub list_state: ListState,
    pub detail_scroll: ListSelection,
    pub patch_data: Option<Vec<DiffFile>>,
    pub patch_line_count: usize,
    pub save_message: Option<String>,
}

// Dialog State
#[derive(Debug, Default)]
pub struct HelpDialogState {
    pub scroll: ListSelection,
    pub total_lines: usize,
}

impl HelpDialogState {
    pub fn new(total_lines: usize) -> Self {
        Self {
            scroll: ListSelection::default(),
            total_lines,
        }
    }
}

#[derive(Debug, Default)]
pub struct CommandDialogState {}

#[derive(Debug, Default)]
pub struct CommitDialogState {
    pub operation: Operation,
}

#[derive(Debug, Default)]
pub struct ProgressDialogState {
    pub text: String,
}

/// ブランチマージダイアログの状態
#[derive(Debug, Default)]
pub struct BranchMergeDialogState {
    pub branch_name: String,
    pub selected_option: ListSelection,
}

impl BranchMergeDialogState {
    pub fn new(branch_name: &str) -> Self {
        BranchMergeDialogState {
            branch_name: branch_name.to_string(),
            selected_option: ListSelection::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BranchDeleteOption {
    #[default]
    Normal,
    Force,
}

impl BranchDeleteOption {
    pub fn toggle(&self) -> Self {
        match self {
            Self::Normal => Self::Force,
            Self::Force => Self::Normal,
        }
    }
}

#[derive(Debug)]
pub struct PushConfirmDialogState {
    pub remote: String,
    pub branch_name: String,
    pub on_confirm: Message,
}

#[derive(Debug)]
pub struct ResetConfirmDialogState {
    pub target_commit_hash: String,
    pub target_commit_message: String,
    pub mode: ListSelection,
}

#[derive(Debug)]
pub struct RevertConfirmDialogState {
    pub target_commit_hash: String,
    pub target_commit_message: String,
    pub is_merge: bool,
    pub parent_count: usize,
    pub parent_hashes: Vec<String>,
    pub mainline: ListSelection,
}

impl ResetConfirmDialogState {
    pub fn new(commit_hash: &str, commit_message: &str) -> Self {
        Self {
            target_commit_hash: commit_hash.to_string(),
            target_commit_message: commit_message.to_string(),
            mode: ListSelection::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchDeleteDialogState {
    pub branch_name: String,
    pub selected_option: BranchDeleteOption,
}

impl BranchDeleteDialogState {
    pub fn new(branch_name: impl Into<String>) -> Self {
        Self {
            branch_name: branch_name.into(),
            selected_option: BranchDeleteOption::Normal,
        }
    }
}

#[derive(Debug)]
pub struct BranchCreateDialogState {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationLog {
    pub text: String,
    pub kind: OperationLogKind,
}

impl OperationLog {
    pub fn new(text: impl Into<String>, kind: OperationLogKind) -> Self {
        Self {
            text: text.into(),
            kind,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn kind(&self) -> OperationLogKind {
        self.kind
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    Log,
    File,
    Branch,
    Tag,
    Stash,
}

#[derive(Debug)]
pub enum Dialog {
    CommandPalette {
        state: CommandDialogState,
        textarea: TextArea<'static>,
    },
    Commit {
        state: CommitDialogState,
        textarea: TextArea<'static>,
    },
    Progress(ProgressDialogState),
    BranchDelete(BranchDeleteDialogState),
    BranchCreate {
        state: BranchCreateDialogState,
        textarea: TextArea<'static>,
    },
    BranchMerge(BranchMergeDialogState),
    Confirm(ConfirmDialogState),
    PushConfirm(PushConfirmDialogState),
    ResetConfirm(ResetConfirmDialogState),
    RevertConfirmDialog(RevertConfirmDialogState),
    CombineCommitDialog(CombineCommitDialogState),
    SelectRemoteDialog(SelectRemoteDialogState),
    SelectRemoteBranchDialog(SelectRemoteBranchDialogState),
    Help(HelpDialogState),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationLogKind {
    Normal,
    Error,
    Alert,
}

/// 確認ダイアログのステート
#[derive(Debug)]
pub struct ConfirmDialogState {
    pub message: String,
    pub on_confirm: Message,
}

/// StatBar表示用の行モデル
#[derive(Debug)]
pub struct StatLine {
    pub file_name: String,
    pub name_padding: usize,
    pub changes_padding: usize,
    pub add: usize,
    pub del: usize,
    pub total: usize,
}

/// State Paneに表示用の状態
#[derive(Debug, Default)]
pub enum RepositorySummary {
    #[default]
    Clean,
    ChangesPresent,
    OperationInProgress(OperationState),
    Conflict,
}

/// コミットまとめ確認ダイアログステート
#[derive(Debug)]
pub struct CombineCommitDialogState {
    pub count: usize,
    pub mode: ListSelection,
}

impl CombineCommitDialogState {
    pub fn new(count: usize) -> Self {
        Self {
            count,
            mode: ListSelection::default(),
        }
    }
}

#[derive(Debug)]
pub struct SelectRemoteDialogState {
    pub selection: ListSelection,
    pub list_state: ListState,
    pub operation: Operation,
}

impl SelectRemoteDialogState {
    pub fn new(operation: Operation) -> Self {
        Self {
            selection: ListSelection::default(),
            list_state: ListState::default(),
            operation,
        }
    }
}

#[derive(Debug, Default)]
pub struct SelectRemoteBranchDialogState {
    pub selection: ListSelection,
    pub list_state: ListState,
}

/// コミットのまとめ方の種類
#[derive(Debug, PartialEq, Eq, Default, Clone, Copy)]
pub enum CombineMode {
    #[default]
    Fixup,
    Squash,
}

impl RepositorySummary {
    pub fn from_repository(state: &RepositoryState) -> Self {
        let has_conflict = state.files.iter().any(|file| {
            file.index_status == FileStatus::Conflicted
                || file.worktree_status == FileStatus::Conflicted
        });

        if has_conflict {
            return Self::Conflict;
        }

        if !matches!(state.operation_state, OperationState::None) {
            return Self::OperationInProgress(state.operation_state);
        }

        let has_changes = state.files.iter().any(|file| {
            file.index_status != FileStatus::Unmodified
                || file.worktree_status != FileStatus::Unmodified
        });

        if has_changes {
            return Self::ChangesPresent;
        }

        Self::Clean
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_selection_empty() {
        let mut sel = ListSelection::default();
        assert_eq!(sel.selected_index, 0);

        sel.select_next(0);
        assert_eq!(sel.selected_index, 0);

        sel.select_prev();
        assert_eq!(sel.selected_index, 0);

        sel.clamp(0);
        assert_eq!(sel.selected_index, 0);
    }

    #[test]
    fn test_list_selection_navigation() {
        let mut sel = ListSelection::default();
        let count = 3;

        sel.select_next(count);
        assert_eq!(sel.selected_index, 1);

        sel.select_next(count);
        assert_eq!(sel.selected_index, 2);

        // 境界値：末尾以上には進まない
        sel.select_next(count);
        assert_eq!(sel.selected_index, 2);

        sel.select_prev();
        assert_eq!(sel.selected_index, 1);

        sel.select_prev();
        assert_eq!(sel.selected_index, 0);

        // 境界値：0未満には戻らない
        sel.select_prev();
        assert_eq!(sel.selected_index, 0);
    }

    #[test]
    fn test_list_selection_clamp() {
        let mut sel = ListSelection {
            selected_index: 5,
            scroll_offset: 2,
        };

        // アイテム数が縮小した場合に末尾インデックスへ調整される
        sel.clamp(3);
        assert_eq!(sel.selected_index, 2);

        // アイテム数が0になった場合
        sel.clamp(0);
        assert_eq!(sel.selected_index, 0);
        assert_eq!(sel.scroll_offset, 0);
    }

    #[test]
    fn test_operation_log() {
        let mut state = UiState::default();
        assert!(state.operation_log.is_empty());

        state.add_log("Command executed", OperationLogKind::Normal);
        assert_eq!(state.operation_log.len(), 1);
        assert_eq!(state.operation_log[0].text(), "Command executed");
        assert_eq!(state.operation_log[0].kind(), OperationLogKind::Normal);
    }
}

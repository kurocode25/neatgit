//! Tag 関連のモデルを実装するモジュール

use super::*;

#[derive(Debug, Default)]
pub struct TagScreenState {
    pub mode: TagScreenMode,
    pub tag_selection: ListSelection,
    pub deteil_selection: ListSelection,
    pub tag_list_state: ListState,
    pub deteil_list_state: ListState,
}

impl ScreenState for TagScreenState {
    fn reset_cursor(&mut self) {
        self.mode = TagScreenMode::List;
        self.tag_selection.selected_index = 0;
        self.deteil_selection.selected_index = 0;
    }
}

/// タグ画面のモードを定義するエナム
#[derive(Debug, Default, PartialEq)]
pub enum TagScreenMode {
    /// タグ一覧表示モード（デフォルト）
    #[default]
    List,
    /// 個別タグの詳細を表示するモード
    TagDetail,
    /// パッチ適用時の詳細を確認するモード
    PatchDetail,
}

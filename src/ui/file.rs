//! ファイル画面の描画を担当するモジュール

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Margin, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{
        Block, BorderType, List, ListItem, Paragraph, Scrollbar, ScrollbarOrientation,
        ScrollbarState,
    },
};

use crate::{
    app::Application,
    git::model::{FileStatus, GitFile},
    ui::{
        common::create_diff_hunks,
        model::{DiffFileView, FileScreenFocus},
    },
};

/// ファイル画面の描画
pub fn render(frame: &mut Frame, app: &mut Application, area: Rect) {
    //  レイアウト設定
    let [top, bottom] = Layout::vertical([Constraint::Length(7), Constraint::Min(0)]).areas(area);
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(bottom);

    let state = &mut app.app_state.ui_state.file_screen_state;
    let selected_index = state.file_select.selected_index;
    let selected_file = app.app_state.repo_state.files.get(selected_index);
    let unstaged_views = &state.unstaged_view;
    let staged_views = &state.staged_view;
    let s_file: Option<&DiffFileView> = select_diff_file_view(staged_views, selected_file);
    let u_file: Option<&DiffFileView> = select_diff_file_view(unstaged_views, selected_file);
    let s_cursor_index = state.staged_cursor.selected_index;
    let u_cursor_index = state.unstaged_cursor.selected_index;

    // File表示用ペイン
    let files_pane = List::new(create_index_file_list(&app.app_state.repo_state.files))
        .block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .title(" Files ")
                .style(if state.focus == FileScreenFocus::Files {
                    Style::new().green()
                } else {
                    Style::new()
                }),
        )
        .highlight_style(if state.focus == FileScreenFocus::Files {
            Style::new().on_green().black()
        } else {
            Style::new().on_gray().black()
        });

    // インデックスHunk表示用ペイン
    let staged_hunks_pane = Paragraph::new(if let Some(file) = s_file {
        if file.file.is_binary {
            vec!["Binary file; contents are not displayed.".into()]
        } else if state.focus == FileScreenFocus::StagedHunks {
            create_diff_hunks(
                &file.file,
                file.get_selected_hunk(s_cursor_index),
                right.width,
            )
        } else {
            create_diff_hunks(&file.file, None, right.width)
        }
    } else {
        vec![]
    })
    .block(
        Block::bordered()
            .border_type(BorderType::Rounded)
            .title(" Staged Hunks ")
            .style(if state.focus == FileScreenFocus::StagedHunks {
                Style::new().green()
            } else {
                Style::new()
            }),
    )
    .scroll((s_cursor_index as u16, 0));

    // ファイル用リストステート
    let file_list_status = &mut state.list_state;
    file_list_status.select(Some(state.file_select.selected_index));

    // スクロールバー
    let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .end_symbol(None)
        .begin_symbol(None);
    let mut scrollbar_state = ScrollbarState::new(app.app_state.repo_state.files.len())
        .position(state.file_select.selected_index);

    // 未インデックスHunk表示用ペイン
    let unstaged_hunks_pane = Paragraph::new(if let Some(file) = u_file {
        if file.file.is_binary {
            vec!["Binary file; contents are not displayed.".into()]
        } else if state.focus == FileScreenFocus::UnstagedHunks {
            create_diff_hunks(
                &file.file,
                file.get_selected_hunk(u_cursor_index),
                left.width,
            )
        } else {
            create_diff_hunks(&file.file, None, left.width)
        }
    } else {
        vec![]
    })
    .block(
        Block::bordered()
            .border_type(BorderType::Rounded)
            .title(" Unstaged Hunks ")
            .style(if state.focus == FileScreenFocus::UnstagedHunks {
                Style::new().green()
            } else {
                Style::new()
            }),
    )
    .scroll((u_cursor_index as u16, 0));

    // 描画処理
    frame.render_stateful_widget(files_pane, top, file_list_status);
    frame.render_stateful_widget(
        scrollbar,
        top.inner(Margin {
            horizontal: 0,
            vertical: 1,
        }),
        &mut scrollbar_state,
    );
    frame.render_widget(unstaged_hunks_pane, left);
    frame.render_widget(staged_hunks_pane, right);
}

fn create_index_file_list(files: &[GitFile]) -> Vec<ListItem<'_>> {
    files.iter().map(|f| create_file_item_line(f)).collect()
}

/// ファイルの表示行を生成
fn create_file_item_line<'a>(file: &'a GitFile) -> ListItem<'a> {
    ListItem::new(Line::from(vec![
        status_to_mark(file),
        Span::from(" "),
        create_colored_file_path(file),
    ]))
}

fn status_to_mark<'a>(file: &'a GitFile) -> Span<'a> {
    // 新規ファイル
    if file.index_status == FileStatus::Untracked && file.worktree_status == FileStatus::Untracked {
        Span::from(format!(
            "{}{}",
            status_to_char(file.worktree_status),
            status_to_char(file.index_status)
        ))
        .red()
    // worktreeとindex両方に変更があるファイル
    } else if file.index_status != FileStatus::Unmodified
        && file.worktree_status != FileStatus::Unmodified
    {
        Span::from(format!(
            "{}{}",
            status_to_char(file.worktree_status),
            status_to_char(file.index_status)
        ))
        .yellow()
    // indexのみにステージされたファイル
    } else if file.index_status != FileStatus::Unmodified {
        Span::from(format!(
            "{}{}",
            status_to_char(file.worktree_status),
            status_to_char(file.index_status)
        ))
        .blue()
    } else {
        Span::from(format!(
            "{}{}",
            status_to_char(file.worktree_status),
            status_to_char(file.index_status)
        ))
        .white()
    }
}

fn create_colored_file_path(file: &GitFile) -> Span<'_> {
    if file.index_status == FileStatus::Modified || file.index_status == FileStatus::Added {
        Span::from(file.path.to_string_lossy().to_string()).blue()
    } else {
        Span::from(file.path.to_string_lossy().to_string()).white()
    }
}

/// DiffFileView配列からPath名と同一のものを一つ選ぶ
fn select_diff_file_view<'a>(
    files: &'a [DiffFileView],
    file: Option<&GitFile>,
) -> Option<&'a DiffFileView> {
    let file_path = &file?.path;
    files.iter().find(|view| view.matches_path(file_path))
}

/// FileStatus を対応する 1 文字の文字列/記号に変換する
fn status_to_char(status: FileStatus) -> &'static str {
    match status {
        FileStatus::Unmodified => "_",
        FileStatus::Modified => "M",
        FileStatus::Added => "A",
        FileStatus::Deleted => "D",
        FileStatus::Renamed => "R",
        FileStatus::Copied => "C",
        FileStatus::Untracked => "?",
        FileStatus::Conflicted => "U",
    }
}

/// ファイル状態を記号（例: "MM", "A ", " M", "??" など）に変換
pub fn convert_file_state(file: &GitFile) -> String {
    format!(
        "{}{}",
        status_to_char(file.index_status),
        status_to_char(file.worktree_status)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_convert_file_state() {
        let file = GitFile {
            path: PathBuf::from("test.txt"),
            index_status: FileStatus::Modified,
            worktree_status: FileStatus::Modified,
        };
        assert_eq!(convert_file_state(&file), "MM");

        let file = GitFile {
            path: PathBuf::from("test.txt"),
            index_status: FileStatus::Added,
            worktree_status: FileStatus::Unmodified,
        };
        assert_eq!(convert_file_state(&file), "A_");

        let file = GitFile {
            path: PathBuf::from("test.txt"),
            index_status: FileStatus::Unmodified,
            worktree_status: FileStatus::Modified,
        };
        assert_eq!(convert_file_state(&file), "_M");

        let file = GitFile {
            path: PathBuf::from("test.txt"),
            index_status: FileStatus::Untracked,
            worktree_status: FileStatus::Untracked,
        };
        assert_eq!(convert_file_state(&file), "??");

        let file = GitFile {
            path: PathBuf::from("test.txt"),
            index_status: FileStatus::Conflicted,
            worktree_status: FileStatus::Conflicted,
        };
        assert_eq!(convert_file_state(&file), "UU");
    }
}

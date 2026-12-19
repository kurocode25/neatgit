//! ブランチ画面の描画を担当するモジュール

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, List, ListItem, Scrollbar, ScrollbarOrientation, ScrollbarState},
};

use crate::{
    app::Application,
    git::model::Branch,
    ui::{common, graph::Graph, model::Mode},
};

pub fn render(frame: &mut Frame, app: &mut Application, area: Rect) {
    let mut graph_engin = Graph::default();
    let state = &mut app.app_state.ui_state.branch_screen_state;
    // レイアウト設定
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(30), Constraint::Percentage(70)]).areas(area);

    let local_branches = &app.app_state.repo_state.get_local_branches();
    let branch_list = List::new(create_branch_list(local_branches))
        .block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .style(if state.mode == Mode::List {
                    Style::new().green()
                } else {
                    Style::new().white()
                })
                .title(" Branch List "),
        )
        .highlight_style(if state.mode == Mode::List {
            Style::new().on_green().black()
        } else {
            Style::new().on_gray().black()
        });

    // リストステート
    let list_state = &mut state.list_state;
    list_state.select(Some(state.selection.selected_index));

    match state.mode {
        Mode::List => {
            frame.render_stateful_widget(branch_list, area, list_state);
        }
        Mode::Detail => {
            let commits = common::create_commit_list(
                &mut graph_engin,
                state.commits.as_deref().unwrap_or_default(),
                &app.app_state.repo_state.branches,
                false,
            );
            let item_count = commits.len();
            let commit_list = List::new(commits)
                .block(
                    Block::bordered()
                        .title(" Log ")
                        .border_type(BorderType::Rounded)
                        .green(),
                )
                .white()
                .highlight_style(Style::new().on_green().black());

            // コミットリストステート
            let commit_list_state = &mut state.commit_list_state;
            commit_list_state.select(Some(state.detail_selection.selected_index));

            // スクロールバー
            let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None);
            let mut scrollbar_state =
                ScrollbarState::new(item_count).position(state.detail_selection.selected_index);

            // 描画
            frame.render_stateful_widget(commit_list, right, commit_list_state);
            frame.render_stateful_widget(
                scrollbar,
                right.inner(ratatui::layout::Margin {
                    horizontal: 0,
                    vertical: 1,
                }),
                &mut scrollbar_state,
            );
            frame.render_stateful_widget(branch_list, left, list_state);
        }
        Mode::MultiSelect => {}
    }
}

fn create_branch_list<'a>(branches: &'a [&Branch]) -> Vec<ListItem<'a>> {
    branches
        .iter()
        .map(|branch| {
            let mark = if branch.is_head { "* " } else { "  " };
            ListItem::new(Line::from(vec![
                Span::from(mark).green(),
                Span::from(&branch.name).style(if branch.is_head {
                    Style::new().blue()
                } else {
                    Style::new().white()
                }),
            ]))
        })
        .collect()
}

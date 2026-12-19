//! Gitログ画面の描画を担当するモジュール

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Margin, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, List, ListItem, Scrollbar, ScrollbarOrientation, ScrollbarState},
};

use crate::{
    app::Application,
    git::model::{Branch, Commit, CommitDetail},
    ui::{
        common::{
            self, calc_stat_bar, create_diff_file_lines, create_marge_line, create_stat_line,
            create_stat_summary,
        },
        graph::Graph,
        model::Mode,
    },
};

pub fn render(frame: &mut Frame, app: &mut Application, area: Rect) {
    let screen_state = &mut app.app_state.ui_state.log_screen_state;
    let graph_engin = &mut Graph::default();
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(30), Constraint::Percentage(70)]).areas(area);
    let items = common::create_commit_list(
        graph_engin,
        &app.app_state.repo_state.commits,
        &app.app_state.repo_state.branches,
        false,
    );
    let list = List::new(items)
        .block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .title(" Commit Log ")
                .border_style(match screen_state.mode {
                    Mode::List => Style::new().green(),
                    _ => Style::new().white(),
                }),
        )
        .white()
        .highlight_style(Style::new().black().on_green());

    // スクロールバー
    let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .begin_symbol(None)
        .end_symbol(None);
    let mut scrollbar_state = ScrollbarState::new(app.app_state.repo_state.commits.len())
        .position(screen_state.selection.selected_index);

    // リストステート
    let list_state = &mut screen_state.list_state;
    list_state.select(Some(screen_state.selection.selected_index));

    // 描画
    match screen_state.mode {
        Mode::List => {
            frame.render_stateful_widget(list, area, list_state);
            frame.render_stateful_widget(
                scrollbar,
                area.inner(Margin {
                    vertical: 1,
                    horizontal: 0,
                }),
                &mut scrollbar_state,
            );
        }
        Mode::MultiSelect => {
            if let (Some(f), Some(t)) = (screen_state.select_from, screen_state.select_to) {
                graph_engin.clear();
                let from = f.min(t);
                let to = f.max(t);
                let items = create_select_commit_list(
                    graph_engin,
                    &app.app_state.repo_state.commits,
                    &app.app_state.repo_state.branches,
                    from,
                    to,
                );
                let list = List::new(items)
                    .block(
                        Block::bordered()
                            .border_type(BorderType::Rounded)
                            .title(" Commit Log ")
                            .border_style(match screen_state.mode {
                                Mode::List => Style::new().green(),
                                _ => Style::new().white(),
                            }),
                    )
                    .white();
                frame.render_stateful_widget(list, area, list_state);
                frame.render_stateful_widget(
                    scrollbar,
                    area.inner(Margin {
                        vertical: 1,
                        horizontal: 0,
                    }),
                    &mut scrollbar_state,
                );
            }
        }
        Mode::Detail => {
            let mini_list = list.highlight_style(Style::new().black().on_gray());
            frame.render_stateful_widget(mini_list, left, list_state);
            frame.render_stateful_widget(
                scrollbar,
                left.inner(Margin {
                    vertical: 1,
                    horizontal: 0,
                }),
                &mut scrollbar_state,
            );

            let commit = &app.app_state.repo_state.commits[screen_state.selection.selected_index];
            let detail_lines = screen_state
                .commit_detail
                .as_ref()
                .map(|d| create_commit_detail(d, commit));
            let line_detail_pane = match detail_lines {
                Some(lines) => List::new(lines)
                    .block(Block::bordered().border_type(BorderType::Rounded).green())
                    .highlight_style(Style::new().black().on_green())
                    .white(),
                None => List::new(vec![""]),
            };

            let detail_list_state = &mut screen_state.detail_list_state;
            detail_list_state.select(Some(screen_state.detail_scroll.selected_index));
            // スクロールバー
            let detail_scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None);
            let mut detail_scrollbar_state = ScrollbarState::new(screen_state.detail_len)
                .position(screen_state.detail_scroll.selected_index);

            frame.render_stateful_widget(line_detail_pane, right, detail_list_state);
            frame.render_stateful_widget(
                detail_scrollbar,
                right.inner(Margin {
                    horizontal: 0,
                    vertical: 1,
                }),
                &mut detail_scrollbar_state,
            );
        }
    }
}

fn create_select_commit_list<'a>(
    graph_engin: &'a mut Graph,
    commits: &'a [Commit],
    branches: &'a [Branch],
    from: usize,
    to: usize,
) -> Vec<ListItem<'a>> {
    commits
        .iter()
        .enumerate()
        .map(|(index, commit)| {
            if index >= from && index <= to {
                if commit.is_merge() {
                    ListItem::from(
                        Line::from(common::create_commit_line(
                            graph_engin,
                            commit,
                            branches,
                            true,
                        ))
                        .on_dark_gray()
                        .black(),
                    )
                } else {
                    ListItem::from(
                        Line::from(common::create_commit_line(
                            graph_engin,
                            commit,
                            branches,
                            true,
                        ))
                        .on_light_blue()
                        .black(),
                    )
                }
            } else {
                ListItem::from(Line::from(common::create_commit_line(
                    graph_engin,
                    commit,
                    branches,
                    false,
                )))
            }
        })
        .collect()
}

/// CommitDetailを受け取って出力を構築
pub fn create_commit_detail<'a>(
    commit_detail: &'a CommitDetail,
    commit: &'a Commit,
) -> Vec<Line<'a>> {
    // Margeコミットか判定
    // 判定基準：親コミットを2以上持つこと
    let is_marge = commit.parents.len() > 1;
    let mut lines: Vec<Line<'_>> = if is_marge {
        vec![
            Line::from(format!("commit {}", commit_detail.hash)).yellow(),
            Line::from(create_marge_line(commit)),
            Line::from(format!(
                "Author: {} <{}>",
                commit_detail.author, commit_detail.email
            ))
            .white(),
            Line::from(format!("Date:   {}", commit_detail.date)),
            Line::from(""),
            Line::from(format!("    {}", commit_detail.message.subject)).white(),
        ]
    } else {
        vec![
            Line::from(format!("commit {}", commit_detail.hash)).yellow(),
            Line::from(format!(
                "Author: {} <{}>",
                commit_detail.author, commit_detail.email
            ))
            .white(),
            Line::from(format!("Date:   {}", commit_detail.date)),
            Line::from(""),
            Line::from(format!("    {}", commit_detail.message.subject)).white(),
        ]
    };

    for body in &commit_detail.message.bodys {
        lines.push(Line::from(format!("    {}", body)));
    }

    lines.push(Line::from(Span::from("")));
    lines.push(Line::from(Span::from("---")));

    for stat in calc_stat_bar(&commit_detail.stats) {
        let spans = create_stat_line(&stat);
        lines.push(Line::from(spans));
    }
    lines.push(create_stat_summary(&commit_detail.stats));

    lines.push(Line::from(Span::from("")));

    if !is_marge {
        for file in &commit_detail.files {
            lines.append(&mut create_diff_file_lines(file));
        }
    }
    lines
}

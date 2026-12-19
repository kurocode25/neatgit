//! Stash画面の描画を担当するモジュール

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, List, ListItem, Paragraph},
};

use crate::{
    app::Application,
    git::model::Stash,
    ui::{common::create_diff_file_lines, model::Mode},
};

pub fn render(frame: &mut Frame, app: &mut Application, area: Rect) {
    // レイアウト設定
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(30), Constraint::Percentage(70)]).areas(area);

    let screen_state = &mut app.app_state.ui_state.stash_screen_state;
    let block_list = Block::bordered()
        .border_type(BorderType::Rounded)
        .style(match screen_state.mode {
            Mode::List => Style::default().green(),
            Mode::Detail => Style::default().white(),
            _ => Style::new(),
        })
        .title(" Stash ");

    let author_max = app
        .app_state
        .repo_state
        .stashes
        .iter()
        .map(|s| s.author.len())
        .max();
    let list = if let Some(max) = author_max {
        List::new(
            app.app_state
                .repo_state
                .stashes
                .iter()
                .map(|stash| {
                    let padding = max.saturating_sub(stash.author.len()) + 1;
                    create_stash_listitem(stash, padding)
                })
                .collect::<Vec<ListItem>>(),
        )
        .highlight_style(match screen_state.mode {
            Mode::List => Style::default().black().on_green(),
            _ => Style::default().black().on_gray(),
        })
        .white()
    } else {
        List::default()
    };

    let list_state = &mut screen_state.list_state;
    list_state.select(Some(screen_state.selection.selected_index));

    match screen_state.mode {
        Mode::List => {
            let list_area = block_list.inner(area);
            // 描画
            frame.render_widget(block_list, area);
            frame.render_stateful_widget(list, list_area, list_state);
        }
        Mode::Detail => {
            let block_patch = Block::bordered()
                .title(" Stash patch ")
                .border_type(BorderType::Rounded)
                .green();
            let list_area = block_list.inner(left);
            let patch_area = block_patch.inner(right);

            if let Some(files) = &screen_state.patch_data {
                let mut lines: Vec<Line<'_>> = vec![];
                for file in files {
                    lines.append(&mut create_diff_file_lines(file));
                }
                let paragraph = Paragraph::new(lines)
                    .white()
                    .scroll((screen_state.detail_scroll.selected_index as u16, 0));

                frame.render_widget(block_list, left);
                frame.render_stateful_widget(list, list_area, list_state);
                frame.render_widget(block_patch, right);
                frame.render_widget(paragraph, patch_area);
            }
        }
        _ => {}
    }
}

fn create_stash_listitem<'a>(stash: &'a Stash, padding: usize) -> ListItem<'a> {
    ListItem::new(Line::from(vec![
        Span::from(&stash.date).blue(),
        Span::from(" "),
        Span::from(&stash.author).yellow(),
        Span::from(" ".repeat(padding)),
        Span::from(&stash.message),
    ]))
}

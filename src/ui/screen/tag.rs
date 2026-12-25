//! Tag画面の描画を担当するモジュール

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Style, Stylize},
    text::Line,
    widgets::{Block, BorderType, List, ListItem},
};

use crate::{
    app::Application,
    git::model::LocalTag,
    ui::{graph::Graph, model::tag::TagScreenMode},
};

pub fn render(frame: &mut Frame, app: &mut Application, area: Rect) {
    let _graph_engin = Graph::default();
    // レイアウト設定
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(30), Constraint::Percentage(70)]).areas(area);
    let screen_state = &mut app.app_state.ui_state.tag_screen_state;
    let repo_state = &app.app_state.repo_state;
    let tag_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .green()
        .title("Tags");
    let tag_list = List::new(create_tag_list(&repo_state.tags))
        .white()
        .highlight_style(Style::new().on_green().black());
    let list_state = &mut screen_state.tag_list_state;
    list_state.select(Some(screen_state.tag_selection.selected_index));

    match screen_state.mode {
        TagScreenMode::List => {
            let block_inner = tag_block.inner(area);
            frame.render_widget(tag_block, area);
            frame.render_stateful_widget(tag_list, block_inner, list_state);
        }
        TagScreenMode::TagDetail => {
            let detail_block = Block::bordered()
                .green()
                .title(" Tag Detail ")
                .border_type(BorderType::Rounded);
            let block_inner = tag_block.inner(left);
            frame.render_widget(tag_block, left);
            frame.render_stateful_widget(tag_list, block_inner, list_state);
            frame.render_widget(detail_block, right);
        }
        _ => {}
    }
}

fn create_tag_list<'a>(tags: &'a [LocalTag]) -> Vec<ListItem<'a>> {
    tags.iter()
        .map(|tag| ListItem::from(Line::from(&tag.name as &str)))
        .collect::<Vec<_>>()
}

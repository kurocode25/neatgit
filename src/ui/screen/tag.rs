//! Tag画面の描画を担当するモジュール

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, List, ListItem, Paragraph},
};

use crate::{
    app::Application,
    git::model::{LocalTag, TagType},
    ui::model::tag::TagScreenMode,
};

pub fn render(frame: &mut Frame, app: &mut Application, area: Rect) {
    // レイアウト設定
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(30), Constraint::Percentage(70)]).areas(area);
    let screen_state = &mut app.app_state.ui_state.tag_screen_state;
    let repo_state = &app.app_state.repo_state;
    let tag_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .style(Style::from(if screen_state.mode == TagScreenMode::List {
            Color::Green
        } else {
            Color::White
        }))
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
            if let Some(tag) = repo_state
                .tags
                .get(screen_state.tag_selection.selected_index)
            {
                let detail_block = Block::bordered()
                    .green()
                    .title(" Tag Detail ")
                    .border_type(BorderType::Rounded);
                let block_inner = tag_block.inner(left);
                let detail_block_inner = detail_block.inner(right);
                let tag_detail_paragraph = Paragraph::new(create_tag_detail_display(tag)).white();
                frame.render_widget(tag_block, left);
                frame.render_stateful_widget(tag_list, block_inner, list_state);
                frame.render_widget(detail_block, right);
                frame.render_widget(tag_detail_paragraph, detail_block_inner);
            }
        }
        _ => {}
    }
}

fn create_tag_list<'a>(tags: &'a [LocalTag]) -> Vec<ListItem<'a>> {
    tags.iter()
        .map(|tag| ListItem::from(Line::from(&tag.name as &str)))
        .collect::<Vec<_>>()
}

fn create_tag_detail_display(tag: &LocalTag) -> Vec<Line<'_>> {
    let mut vec: Vec<Line<'_>> = vec![
        Line::from(vec![
            Span::from("Kind        "),
            Span::from(match tag.tag_type {
                TagType::Annotated => "Annotated",
                TagType::Lightweight => "Lightweight",
            }),
        ]),
        Line::from(vec![Span::from("Name        "), Span::from(&tag.name)]),
        Line::from(vec![
            Span::from("Target OID  "),
            Span::from(tag.get_target()),
        ]),
        Line::from(vec![
            Span::from("Target Type "),
            Span::from(tag.get_target_type()),
        ]),
    ];

    if let Some(an_tag) = &tag.annotation {
        if let Some(tagger) = &an_tag.tagger {
            vec.push(Line::from(vec![
                Span::from("Tagger      "),
                Span::from(&tagger.name),
                Span::from(" <"),
                Span::from(&tagger.email),
                Span::from(">"),
            ]));
        }
        let mut msg_vec = vec![Line::from(""), Line::from(vec![Span::from("Message:")])];
        let v: Vec<Line<'_>> = an_tag
            .message
            .split("\n")
            .map(|msg| Line::from(Span::from(msg)))
            .collect();
        msg_vec.extend(v);
        vec.extend(msg_vec);
    }
    vec
}

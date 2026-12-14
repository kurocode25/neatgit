/// ブランチマージ時のオプション選択ダイアログの表示モジュール
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Stylize,
    text::{Line, Span},
    widgets::{Block, BorderType, List, ListItem, Paragraph},
};

use crate::{app::Application, ui::model::Dialog};

/// ブランチ名入力ダイアログの描画
pub fn render(frame: &mut Frame, app: &Application, area: Rect) {
    if let Some(Dialog::BranchMerge(state)) = &app.app_state.ui_state.dialog {
        // レイアウト設定
        let center = area.centered(Constraint::Length(54), Constraint::Length(9));
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .title(" Select Merge Option ")
            .yellow();
        let inner = block.inner(center);

        let [msg_area, list_area, guide_area] = Layout::vertical([
            Constraint::Length(2),
            Constraint::Length(4),
            Constraint::Length(1),
        ])
        .areas(inner);

        let msg = Paragraph::new(Line::from(vec![
            Span::from("  Merge branch ").white(),
            Span::from(format!("'{}' ", state.branch_name)).yellow(),
            Span::from("?").white(),
        ]));

        // オプションリスト
        let option_list = List::new(create_list_items(&state.selected_option.selected_index));

        // 操作ガイド
        let guide = Paragraph::new(Line::from(vec![
            Span::from("  Merge: ").white(),
            Span::from("Enter").green(),
            Span::from(" | Cancel: ").white(),
            Span::from("ESC").green(),
        ]));
        // 描画処理
        frame.render_widget(block, center);
        frame.render_widget(msg, msg_area);
        frame.render_widget(option_list, list_area);
        frame.render_widget(guide, guide_area);
    }
}

fn create_list_items(selected_index: &usize) -> Vec<ListItem<'_>> {
    let items: &[(usize, &str); 3] = &[
        (0, "Default merge (--ff)"),
        (1, "No first-forward (--no-ff)"),
        (2, "Squash merge (--squash)"),
    ];
    items
        .iter()
        .map(|(i, str)| {
            ListItem::new(Line::from(vec![
                Span::from(if selected_index == i {
                    " > [*] "
                } else {
                    "   [ ] "
                })
                .green(),
                Span::from(*str).white(),
            ]))
        })
        .collect()
}

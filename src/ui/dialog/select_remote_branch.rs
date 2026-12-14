/// リモートブランチ選択ダイアログの表示モジュール
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Stylize,
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, List, ListItem, Paragraph},
};

use crate::{app::Application, ui::model::Dialog};

pub fn render(frame: &mut Frame, app: &mut Application, area: Rect) {
    if let Some(Dialog::SelectRemoteBranchDialog(state)) = &mut app.app_state.ui_state.dialog {
        // レイアウト設定
        let center = area.centered(Constraint::Length(54), Constraint::Length(13));
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .title(" Select Remote Branch ")
            .yellow();
        let inner = block.inner(center);

        let [target_area, list_area, guide_area] = Layout::vertical([
            Constraint::Length(3),
            Constraint::Length(7),
            Constraint::Length(1),
        ])
        .areas(inner);

        let target = Paragraph::new(vec![
            Line::from(" The current branch has no upstream."),
            Line::from(" Select remote branch:"),
        ]);

        let items = app
            .app_state
            .repo_state
            .get_remote_branches()
            .iter()
            .enumerate()
            .map(|(index, branch)| {
                let selected = state.selection.selected_index == index;
                let marker = if selected { "  > (*) " } else { "    ( ) " };
                let remote_style = if selected {
                    Span::from(&branch.name).green().bold()
                } else {
                    Span::from(&branch.name).dark_gray()
                };
                ListItem::new(Line::from(vec![
                    Span::from(marker).green().bold(),
                    remote_style,
                ]))
            })
            .collect::<Vec<_>>();
        let list = List::new(items);
        let list_state = &mut state.list_state;
        list_state.select(Some(state.selection.selected_index));

        // 操作ガイド
        let guide = Paragraph::new(Line::from(vec![
            Span::from(" OK: ").white(),
            Span::from("Enter").green(),
            Span::from(" | Cancel: ").white(),
            Span::from("ESC").green(),
            Span::from(" | Select: ").white(),
            Span::from("j/k or ↑/↓/").green(),
        ]))
        .alignment(ratatui::layout::HorizontalAlignment::Left);

        // 描画処理
        frame.render_widget(Clear, center);
        frame.render_widget(block, center);
        frame.render_widget(target, target_area);
        frame.render_stateful_widget(list, list_area, list_state);
        frame.render_widget(guide, guide_area);
    }
}

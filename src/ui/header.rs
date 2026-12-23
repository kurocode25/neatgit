//! ヘッダーコンポーネント

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    widgets::{Block, BorderType, Tabs},
};

use crate::{app::Application, ui::model::Screen};

pub fn render(frame: &mut Frame, app: &Application, area: Rect) {
    let tab = Tabs::new(vec![
        "[1] Log",
        "[2] File",
        "[3] Branch",
        "[4] Tag",
        "[5] Stash",
    ])
    .block(
        Block::bordered()
            .title(" Navigation")
            .border_type(BorderType::Rounded),
    )
    .highlight_style(Style::new().black().on_light_cyan())
    .select(match app.app_state.ui_state.current_screen {
        Screen::Log => 0,
        Screen::File => 1,
        Screen::Branch => 2,
        Screen::Tag => 3,
        Screen::Stash => 4,
    });

    frame.render_widget(tab, area);
}

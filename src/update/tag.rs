//! タグに関するUpdate処理を担当するモジュール

use color_eyre::eyre::Result;

use crate::{app::Application, ui::model::Mode};

/// タグが選択された場合の処理
pub fn on_tag_selected(app: &mut Application) -> Result<bool> {
    let screen_state = &mut app.app_state.ui_state.tag_screen_state;
    screen_state.mode = Mode::Detail;
    Ok(true)
}

//! UIの描画処理を行なうモジュール

use ratatui::{
    Frame,
    layout::{Constraint, Layout},
    widgets::Clear,
};

use crate::{app::Application, ui::model::Screen};

pub mod branch;
pub mod common;
pub mod dialog;
pub mod file;
pub mod footer;
pub mod graph;
pub mod guide;
pub mod header;
pub mod history;
pub mod log;
pub mod model;
pub mod screen;
pub mod stash;
pub mod state;

/// 描画処理を行なう
pub fn render(frame: &mut Frame, app: &mut Application) {
    // layout setting
    let [header, body, guide, sub, footer] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(1),
        Constraint::Length(2),
        Constraint::Length(6),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    let [sub_left, sub_right] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(sub);

    frame.render_widget(Clear, frame.area());
    // rendering
    // TODO: Neovim terminalでwide characterを含む画面から
    // 別画面へ遷移すると枠線が崩れる。
    // terminal.clear()で回避できるが、描画性能が低下するため暫定対応。
    // 根本原因を調査する。
    match app.app_state.ui_state.current_screen {
        Screen::Log => log::render(frame, app, body),
        Screen::File => file::render(frame, app, body),
        Screen::Branch => branch::render(frame, app, body),
        Screen::Tag => screen::tag::render(frame, app, body),
        Screen::Stash => stash::render(frame, app, body),
    }

    header::render(frame, app, header);
    footer::render(frame, app, footer);
    state::render(frame, app, sub_left);
    history::render(frame, app, sub_right);
    guide::render(frame, app, guide);

    dialog::command_pad::render(frame, app, frame.area());
    dialog::commit::render(frame, app, frame.area());
    dialog::branch_delete::render(frame, app, frame.area());
    dialog::progress::render(frame, app, frame.area());
    dialog::branch_create::render(frame, app, frame.area());
    dialog::branch_merge::render(frame, app, frame.area());
    dialog::confirm::render(frame, app, frame.area());
    dialog::push_confirm::render(frame, app, frame.area());
    dialog::reset_confirm::render(frame, app, frame.area());
    dialog::revert_confirm_dialog::render(frame, app, frame.area());
    dialog::combine_confirm::render(frame, app, frame.area());
    dialog::select_remote::render(frame, app, frame.area());
    dialog::select_remote_branch::render(frame, app, frame.area());
    dialog::help::render(frame, app, frame.area());
}

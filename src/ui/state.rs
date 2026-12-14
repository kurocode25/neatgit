//! ステータス表示画面の描画を担当するモジュール

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Stylize,
    text::{Line, Span},
    widgets::{Block, BorderType, Paragraph},
};

use crate::{
    app::Application,
    git::model::OperationState,
    ui::model::{RepositorySummary, SPINNER_FRAMES},
};

pub fn render(frame: &mut Frame, app: &Application, area: Rect) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .title(" State ");

    // コンテンツの描画領域
    let inner = block.inner(area);
    let [state_area, process_area] =
        Layout::vertical([Constraint::Length(3), Constraint::Length(1)]).areas(inner);

    let current_branch = app.app_state.repo_state.current_branch();
    let state_lines = vec![
        Line::from(vec![
            Span::from(" Branch:  ").white(),
            Span::from(if let Some(branch) = current_branch {
                &branch.name
            } else {
                ""
            })
            .blue(),
        ]),
        Line::from(vec![
            Span::from(" Status:  ").white(),
            create_state_text(&app.app_state.ui_state.summary),
        ]),
    ];

    let state = Paragraph::new(state_lines);
    frame.render_widget(block, area);
    frame.render_widget(state, state_area);

    if let Some(process) = &app.app_state.ui_state.active_process {
        let process = Line::from(vec![
            Span::from(format!(
                " {} ",
                SPINNER_FRAMES[app.app_state.ui_state.spinner_frame % SPINNER_FRAMES.len()]
            ))
            .blue(),
            Span::from(process.to_string()).white(),
        ]);

        frame.render_widget(process, process_area);
    }
}

fn create_state_text(summary: &RepositorySummary) -> Span<'_> {
    match summary {
        RepositorySummary::Clean => Span::from("Clean").green(),
        RepositorySummary::Conflict => Span::from("Conflict").red(),
        RepositorySummary::ChangesPresent => Span::from("Changes Present").yellow(),
        RepositorySummary::OperationInProgress(ope_state) => Span::from(format!(
            "{} in progress",
            create_operation_state_text(ope_state)
        ))
        .red(),
    }
}

fn create_operation_state_text(ope_state: &OperationState) -> String {
    match ope_state {
        OperationState::Rebase => "Rebase".to_string(),
        OperationState::Merge => "Merge".to_string(),
        OperationState::CherryPick => "Cherry-Pick".to_string(),
        _ => "".to_string(),
    }
}

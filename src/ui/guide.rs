//! ヘルプガイド用の表示モジュール

use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Stylize},
    text::{Line, Span},
};

use crate::{
    app::Application,
    git::model::FileStatus,
    ui::model::{FileScreenFocus, Mode, Screen},
};

pub fn render(frame: &mut Frame, app: &Application, area: Rect) {
    let spans = match &app.app_state.ui_state.current_screen {
        Screen::Log => create_log_guid(app),
        Screen::File => create_file_guid(app),
        Screen::Branch => create_branch_guid(app),
        Screen::Tag => vec![],
        Screen::Stash => create_stash_guid(app),
    };

    let line = Line::from(spans);

    frame.render_widget(line, area);
}

fn create_log_guid(app: &Application) -> Vec<Span<'_>> {
    match app.app_state.ui_state.log_screen_state.mode {
        Mode::List => {
            vec![
                Span::from(" Detail: "),
                Span::from("Enter").green(),
                Span::from(" | Edit: "),
                Span::from("e").green(),
                Span::from(" | Reset: "),
                Span::from("r").green(),
                Span::from(" | Revert: "),
                Span::from("v").green(),
                Span::from(" | Select: "),
                Span::from("Shift + j/k or ↑/↓").green(),
            ]
        }
        Mode::Detail => {
            vec![Span::from(" Exit Detail: "), Span::from("ESC").green()]
        }
        Mode::MultiSelect => {
            vec![
                Span::from(" Combine(squash or fixup): "),
                Span::from("c").green(),
                Span::from(" | Exit Multi Select Mode: "),
                Span::from("ESC").green(),
            ]
        }
    }
}

fn create_branch_guid(app: &Application) -> Vec<Span<'_>> {
    match app.app_state.ui_state.branch_screen_state.mode {
        Mode::List => {
            vec![
                Span::from(" Detail: "),
                Span::from("Enter").green(),
                Span::from(" | Switch: "),
                Span::from("s").green(),
                Span::from(" | Create: "),
                Span::from("n").green(),
                Span::from(" | Merge: "),
                Span::from("m").green(),
                Span::from(" | Rebase: "),
                Span::from("b").green(),
                Span::from(" | Delete: "),
                Span::from("d").green(),
            ]
        }
        Mode::Detail => {
            vec![
                Span::from(" Cherry-pick: "),
                Span::from("c").green(),
                Span::from(" | Exit Detail: "),
                Span::from("ESC").green(),
            ]
        }
        Mode::MultiSelect => {
            vec![]
        }
    }
}

fn create_stash_guid(app: &Application) -> Vec<Span<'_>> {
    match app.app_state.ui_state.stash_screen_state.mode {
        Mode::List => {
            vec![
                Span::from(" Detail: "),
                Span::from("Enter").green(),
                Span::from(" | Apply: "),
                Span::from("a").green(),
                Span::from(" | Pop: "),
                Span::from("p").green(),
                Span::from(" | Delete: "),
                Span::from("d").green(),
            ]
        }
        Mode::Detail => {
            vec![Span::from(" Exit Detail: "), Span::from("ESC").green()]
        }
        Mode::MultiSelect => {
            vec![]
        }
    }
}

fn create_file_guid(app: &Application) -> Vec<Span<'_>> {
    let screen_state = &app.app_state.ui_state.file_screen_state;
    let repo_state = &app.app_state.repo_state;
    match screen_state.focus {
        FileScreenFocus::Files => {
            let mut spans = vec![];
            if repo_state.files.is_empty() {
                return vec![
                    Span::from(" To Hunk View: Enter")
                        .dark_gray()
                        .add_modifier(Modifier::CROSSED_OUT),
                    Span::from(" | "),
                    Span::from("Stage / Unstage File: u")
                        .dark_gray()
                        .add_modifier(Modifier::CROSSED_OUT),
                    Span::from(" | "),
                    Span::from("Commit: c")
                        .dark_gray()
                        .add_modifier(Modifier::CROSSED_OUT),
                    Span::from(" | "),
                    Span::from("Stash save: s")
                        .dark_gray()
                        .add_modifier(Modifier::CROSSED_OUT),
                    Span::from(" | "),
                    Span::from("Discard: !")
                        .dark_gray()
                        .add_modifier(Modifier::CROSSED_OUT),
                ];
            }

            spans.extend(vec![
                Span::from(" To Hunk View: "),
                Span::from("Enter").green(),
                Span::from(" | Stage / Unstage File: "),
                Span::from("u").green(),
            ]);

            if screen_state.staged_view.is_empty() {
                spans.extend(vec![
                    Span::from(" | "),
                    Span::from("Commit: c")
                        .dark_gray()
                        .add_modifier(Modifier::CROSSED_OUT),
                ]);
            } else {
                spans.extend(vec![Span::from(" | Commit: "), Span::from("c").green()]);
            }

            spans.extend(vec![Span::from(" | Stash Save: "), Span::from("s").green()]);

            let discard_guid = vec![
                Span::from(" | "),
                Span::from("Discard: !")
                    .dark_gray()
                    .add_modifier(Modifier::CROSSED_OUT),
            ];

            if let Some(target_file) = repo_state
                .files
                .get(screen_state.file_select.selected_index)
            {
                if target_file.worktree_status == FileStatus::Modified
                    || target_file.worktree_status == FileStatus::Deleted
                {
                    spans.extend(vec![Span::from(" | Discard: "), Span::from("!").green()]);
                } else {
                    spans.extend(discard_guid);
                }
            } else {
                spans.extend(discard_guid);
            }

            spans
        }
        FileScreenFocus::StagedHunks => {
            let view = screen_state.get_selected_unstaged_view(&repo_state.files);
            let mut spans = vec![
                Span::from(" Exit Hunk View: "),
                Span::from("ESC").green(),
                Span::from(" | Unstage Hunk: "),
                Span::from("u").green(),
            ];

            let to_unstage_guide: Vec<Span<'_>> = vec![
                Span::from(" | "),
                Span::from("To Unstage Hunk View: Ctrl + h")
                    .dark_gray()
                    .add_modifier(Modifier::CROSSED_OUT),
            ];

            if let Some(v) = view {
                if !v.hunks_meta.is_empty() {
                    spans.extend(vec![
                        Span::from(" | To Unstage Hunk View: "),
                        Span::from("Ctrl + h").green(),
                    ]);
                } else {
                    spans.extend(to_unstage_guide);
                }
            } else {
                spans.extend(to_unstage_guide);
            }
            spans
        }
        FileScreenFocus::UnstagedHunks => {
            let view = screen_state.get_selected_staged_view(&repo_state.files);
            let mut spans = vec![
                Span::from(" Exit Hunk View: "),
                Span::from("ESC").green(),
                Span::from(" | Stage Hunk: "),
                Span::from("u").green(),
                Span::from(" | Discard Hunk: "),
                Span::from("!").green(),
            ];

            let to_stage_guide: Vec<Span<'_>> = vec![
                Span::from(" | "),
                Span::from("To Stage Hunk View: Ctrl + l")
                    .dark_gray()
                    .add_modifier(Modifier::CROSSED_OUT),
            ];

            if let Some(v) = view {
                if !v.hunks_meta.is_empty() {
                    spans.extend(vec![
                        Span::from(" | To Stage Hunk View: "),
                        Span::from("Ctrl + l").green(),
                    ]);
                } else {
                    spans.extend(to_stage_guide);
                }
            } else {
                spans.extend(to_stage_guide);
            }

            spans
        }
    }
}

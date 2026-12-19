//! UI表示に共通の処理を行なうモジュール

use ratatui::{
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::ListItem,
};
use unicode_width::UnicodeWidthStr;

use crate::{
    git::model::{
        Branch, BranchType, Commit, CommitDetail, DiffFile, DiffLineKind, DiffStat, Hunk,
        HunkHeader,
    },
    ui::{
        graph::{Graph, GraphColor},
        model::StatLine,
    },
};

const MAX_GRAPH_WIDTH: usize = 50; // スタットグラフの最大表示幅

/// スタットバー表示の計算
pub fn calc_stat_bar(diff_stats: &[DiffStat]) -> Vec<StatLine> {
    // 最大変更量の計算
    let max_changes = diff_stats
        .iter()
        .map(|stat| stat.add.unwrap_or(0) + stat.delete.unwrap_or(0))
        .max()
        .unwrap_or(0);

    // ファイル名の最大文字幅を算出
    let max_file_width = diff_stats
        .iter()
        .map(|stat| UnicodeWidthStr::width(stat.name.as_str()))
        .max()
        .unwrap_or(0);

    let max_changes_width = diff_stats
        .iter()
        .map(|stat| {
            UnicodeWidthStr::width(
                (stat.add.unwrap_or(0) + stat.delete.unwrap_or(0))
                    .to_string()
                    .as_str(),
            )
        })
        .max()
        .unwrap_or(0);

    // 最大計算量で割り返した値でバー表示用の計算をする
    diff_stats
        .iter()
        .map(|stat| {
            let total = stat.add.unwrap_or(0) + stat.delete.unwrap_or(0);
            let add = if total > MAX_GRAPH_WIDTH {
                (stat.add.unwrap_or(0) * MAX_GRAPH_WIDTH)
                    .checked_div(max_changes)
                    .unwrap_or(0)
            } else {
                stat.add.unwrap_or(0)
            };

            let del = if total > MAX_GRAPH_WIDTH {
                (stat.delete.unwrap_or(0) * MAX_GRAPH_WIDTH)
                    .checked_div(max_changes)
                    .unwrap_or(0)
            } else {
                stat.delete.unwrap_or(0)
            };

            let name_padding =
                max_file_width.saturating_sub(UnicodeWidthStr::width(stat.name.as_str()));
            let changes_padding = max_changes_width
                .saturating_sub(UnicodeWidthStr::width(total.to_string().as_str()));
            StatLine {
                file_name: (&stat.name as &str).to_string(),
                name_padding,
                changes_padding,
                add,
                del,
                total,
            }
        })
        .collect()
}

/// 指定されたHunkの開始位置
pub fn calc_hunk_start_line(file: &DiffFile, index: usize) -> usize {
    if index == 0 {
        0
    } else {
        file.hunks
            .iter()
            .map(|hunk| hunk.lines.len())
            .take(index)
            .sum::<usize>()
            + 1
    }
}

/// スタット表示部分の作成
pub fn create_stat_line(stat: &StatLine) -> Vec<Span<'static>> {
    vec![
        Span::from(stat.file_name.clone()).blue(),
        Span::from(" ".repeat(stat.name_padding)),
        Span::from(" | ".to_string()),
        Span::from(" ".repeat(stat.changes_padding)),
        Span::from(stat.total.to_string()),
        Span::from(" "),
        Span::from("+".repeat(stat.add)).green(),
        Span::from("-".repeat(stat.del)).red(),
    ]
}

/// スタットサマリーの作成
pub fn create_stat_summary(stats: &[DiffStat]) -> Line<'static> {
    let file_cnt = stats.len();
    let add_sum: usize = stats.iter().map(|stat| stat.add.unwrap_or(0)).sum();
    let del_sum: usize = stats.iter().map(|stat| stat.delete.unwrap_or(0)).sum();
    Line::from(format!(
        "{} file changed, {} insertions(+), {} deletitons(-)",
        file_cnt, add_sum, del_sum
    ))
}

/// コミット詳細表示行の計算
pub fn calc_commit_detail_row(commit_detail: &CommitDetail, commit: &Commit) -> usize {
    let is_marge = commit.parents.len() > 1;
    let header_len = if is_marge { 8 } else { 7 };
    let message_body_len = commit_detail.message.bodys.len();
    let stat_len = &commit_detail.stats.len() + 2;
    let file_cnt = &commit_detail.files.len();
    let hunk_header_cnt = &commit_detail
        .files
        .iter()
        .map(|file| file.hunks.len())
        .sum::<usize>();
    let total_hunks = &commit_detail
        .files
        .iter()
        .map(|file| {
            file.hunks
                .iter()
                .map(|hunk| hunk.lines.len())
                .sum::<usize>()
        })
        .sum();

    header_len + message_body_len + stat_len + file_cnt + hunk_header_cnt + total_hunks
}

pub fn calc_patch_row(files: &[DiffFile]) -> usize {
    let file_cnt = files.len();
    let hunk_header_cnt = files.iter().map(|file| file.hunks.len()).sum::<usize>();
    let total_hunks = files
        .iter()
        .map(|file| {
            file.hunks
                .iter()
                .map(|hunk| hunk.lines.len())
                .sum::<usize>()
        })
        .sum::<usize>();
    file_cnt + hunk_header_cnt + total_hunks
}

/// Hunk Headerの表示用Lineを生成
pub fn create_hunk_header(header: &HunkHeader) -> Line<'_> {
    let line = format!(
        "@ -{},{} +{},{} @",
        header.old_start, header.old_count, header.new_start, header.new_count
    );
    let mut spans: Vec<Span> = vec![];
    spans.push(Span::from(line).cyan());
    if let Some(sec) = &header.section {
        spans.push(Span::from(" "));
        spans.push(Span::from(sec));
    }
    Line::from(spans)
}

/// Mergeコミットの場合の詳細表示へ表示行を作成
pub fn create_marge_line<'a>(commit: &'a Commit) -> Vec<Span<'a>> {
    let mut vec = vec![Span::from("Merge:")];
    for hash in &commit.parents {
        vec.push(Span::from(format!(" {}", &hash[..8])));
    }
    vec
}

/// Hunkを描画用の行を生成する
///
/// # Arguments
///
/// - `hunk` - Hunkの参照
/// - `is_selected` - Hunkが選択中かどうか
/// - `width` - 描画エリアの横幅(文末のスペース埋め不要な場合はNone)
///
/// # Returns
///
/// 表示行をLineとしてVectorで返す
pub fn create_hunk_lines<'a>(
    hunk: &'a Hunk,
    is_selected: bool,
    width: Option<u16>,
) -> Vec<Line<'a>> {
    let mut vec = vec![create_hunk_header(&hunk.header)];
    for line in &hunk.lines {
        let padding = width
            .unwrap_or(0)
            .saturating_sub(UnicodeWidthStr::width(line.text.as_str()) as u16);
        let new_line = match line.kind {
            DiffLineKind::Add => {
                if is_selected {
                    Line::from(vec![
                        Span::from(&line.text).black(),
                        Span::from(" ".repeat(padding.into())),
                    ])
                    .on_light_blue()
                } else {
                    Line::from(Span::from(&line.text).green())
                }
            }
            DiffLineKind::Delete => {
                if is_selected {
                    Line::from(vec![
                        Span::from(&line.text).black(),
                        Span::from(" ".repeat(padding.into())),
                    ])
                    .on_gray()
                } else {
                    Line::from(Span::from(&line.text).red())
                }
            }
            _ => Line::from(&line.text as &str).white(),
        };
        vec.push(new_line);
    }
    vec
}

/// File画面用のdiff Hunk表示用
pub fn create_diff_hunks<'a>(
    file: &'a DiffFile,
    index: Option<usize>,
    width: u16,
) -> Vec<Line<'a>> {
    let mut lines: Vec<Line<'_>> = vec![];
    for (i, hunk) in file.hunks.iter().enumerate() {
        let mut vec = match index {
            Some(n) => create_hunk_lines(hunk, i == n, Some(width)),
            None => create_hunk_lines(hunk, false, Some(width)),
        };
        lines.append(&mut vec);
    }
    lines
}

/// Log画面用のdiff表示用
pub fn create_diff_file_lines(file: &DiffFile) -> Vec<Line<'_>> {
    // TODO: バイナリファイルかどうかの判定
    // Hunkの有無を調べる
    let is_binary: bool = false;

    let mut lines: Vec<Line<'_>> = vec![];
    match (&file.old_name, &file.new_name) {
        (None, Some(new_name)) => {
            // 新規作成
            lines.push(Line::from(format!(
                "diff --git a/{}, b/{}",
                new_name, new_name
            )));
        }
        (Some(old_name), Some(new_name)) => {
            // 更新
            lines.push(Line::from(format!(
                "diff --git a/{}, b/{}",
                old_name, new_name
            )));
        }
        (Some(old_name), None) => {
            // 削除
            lines.push(Line::from(format!(
                "diff --git a/{}, b/{}",
                old_name, old_name
            )));
        }
        _ => {} // 新旧どちらもNoneの場合は何もしない
    }
    // hunksの追加
    if !is_binary {
        for hunk in &file.hunks {
            lines.append(&mut create_hunk_lines(hunk, false, None));
        }
    } else {
        // バリナリファイルである旨の記述
    }
    lines
}

pub fn create_commit_list<'a>(
    graph_engin: &mut Graph,
    commits: &'a [Commit],
    branches: &'a [Branch],
    is_selected: bool,
) -> Vec<ListItem<'a>> {
    commits
        .iter()
        .map(|x| {
            ListItem::from(Line::from(create_commit_line(
                graph_engin,
                x,
                branches,
                is_selected,
            )))
        })
        .collect()
}

/// CommitsからList表示用のListItemの配列を作成
fn create_graph_row<'a>(
    graph_engin: &mut Graph,
    commit: &'a Commit,
    is_selected: bool,
) -> Vec<Span<'a>> {
    let glyphs = graph_engin.create_glyphs(commit);
    glyphs
        .into_iter()
        .map(|glyph| {
            Span::from(glyph.shape).style(if is_selected {
                Style::default()
            } else {
                color_to_style(glyph.color)
            })
        })
        .collect()
}

pub const AUTHOR_WIDTH: usize = 15;
/// コミットの表示行を作成
pub fn create_commit_line<'a>(
    graph_engin: &mut Graph,
    commit: &'a Commit,
    branches: &'a [Branch],
    is_selected: bool,
) -> Vec<Span<'a>> {
    let author_width = UnicodeWidthStr::width(commit.author.as_str());
    let author = if author_width > AUTHOR_WIDTH {
        let max_prefix_width = AUTHOR_WIDTH - 3;
        let prefix_end = commit
            .author
            .char_indices()
            .map(|(index, character)| index + character.len_utf8())
            .take_while(|end| UnicodeWidthStr::width(&commit.author[..*end]) <= max_prefix_width)
            .last()
            .unwrap_or(0);
        format!("{}...", &commit.author[..prefix_end])
    } else {
        let padding = AUTHOR_WIDTH - author_width;
        format!("{}{}", commit.author, " ".repeat(padding))
    };

    let mut vec: Vec<Span<'_>> = vec![
        Span::from(&commit.hash[..7]).style(if is_selected {
            Style::default()
        } else {
            Style::default().blue()
        }),
        Span::from(" "),
        Span::from(&commit.time).style(if is_selected {
            Style::default()
        } else {
            Style::default().yellow()
        }),
        Span::from(" "),
        Span::from(author),
        Span::from(" "),
    ];

    let mut message: Vec<Span<'_>> = create_commit_message(commit, branches, is_selected);

    vec.append(&mut create_graph_row(graph_engin, commit, is_selected));
    vec.append(&mut message);
    vec
}

fn create_commit_message<'a>(
    commit: &'a Commit,
    branches: &'a [Branch],
    is_selected: bool,
) -> Vec<Span<'a>> {
    let mut vec: Vec<Span<'_>> = vec![];
    for branch in branches.iter().filter(|b| b.commit_hash == commit.hash) {
        let span = Span::from(format!(" [{}]", branch.name)).style(match branch.branch_type {
            BranchType::Local => {
                if is_selected {
                    Style::default()
                } else {
                    Style::default().green()
                }
            }
            BranchType::Remote => {
                if is_selected {
                    Style::default()
                } else {
                    Style::default().yellow()
                }
            }
        });
        vec.push(span);
    }
    vec.push(Span::from(format!(" {}", commit.message)));
    vec
}

fn color_to_style(color: GraphColor) -> Style {
    match color {
        GraphColor::Red => Style::default().red(),
        GraphColor::Blue => Style::default().blue(),
        GraphColor::Green => Style::default().green(),
        GraphColor::Cyan => Style::default().cyan(),
        GraphColor::Magenta => Style::default().magenta(),
        GraphColor::Yellow => Style::default().yellow(),
        _ => Style::default(),
    }
}

#[cfg(test)]
mod test {
    use crate::{
        git::{model::Commit, parser},
        ui::log,
    };

    use super::*;

    #[test]
    fn test_calc_stat_bar() {
        let stats = vec![
            DiffStat {
                name: "src/update.rs".into(),
                add: Some(19),
                delete: Some(50),
            },
            DiffStat {
                name: "src/file.rs".into(),
                add: Some(150),
                delete: Some(3),
            },
            DiffStat {
                name: "src/dialog.rs".into(),
                add: None,
                delete: Some(40),
            },
        ];

        let lines = calc_stat_bar(&stats);

        // グラフの数値のテスト
        assert_eq!(69, lines[0].total);
        assert_eq!(19 * MAX_GRAPH_WIDTH / 153, lines[0].add);
        assert_eq!(50 * MAX_GRAPH_WIDTH / 153, lines[0].del);
        assert_eq!(150 * MAX_GRAPH_WIDTH / 153, lines[1].add);
        assert_eq!(0, lines[2].add);
        assert_eq!(40, lines[2].del);

        // Paddingのテスト
        assert_eq!(0, lines[0].name_padding);
        assert_eq!(2, lines[1].name_padding);
        assert_eq!(0, lines[2].name_padding);
        assert_eq!(1, lines[0].changes_padding);
        assert_eq!(0, lines[1].changes_padding);
        assert_eq!(1, lines[2].changes_padding);
    }

    #[test]
    fn test_calc_commit_detail_row() {
        let output = "\
Commit:369c43fd16fd6336ab8e582e81484b7d89214010
Author:Code Author
Email:sample@example.com
Date:2026-08-15T17:22:18+09:00
Subject:feat: show more details in commit log
Message-body:
- 各画面の状態のモデル作成
- Config作成
- ダイアログの状態モデル作成


15\t9\tsrc/input.rs
2\t0\tsrc/message.rs
93\t17\tsrc/ui/log.rs
8\t1\tsrc/ui/model.rs
13\t7\tsrc/update.rs

diff --git a/src/input.rs b/src/input.rs
index a733d03..ea3707a 100644
--- a/src/input.rs
+++ b/src/input.rs
@@ -4,7 +4,7 @@ use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};
 use crate::{
     message::Message,
     ui::model::{
-        BranchDialogState, CommandDialogState, CommitDialogState, Dialog, Screen, UiState,
+        BranchDialogState, CommandDialogState, CommitDialogState, Dialog, Mode, Screen, UiState,
     },
 };
 
@@ -98,14 +98,20 @@ fn handle_branch_create_dialog_event(_event: &KeyEvent, _dialog: &BranchDialogSt
 }
 
 /// ログスクリーンイベントの操作
-fn handle_log_screen_event(event: &KeyEvent, _state: &crate::ui::model::LogScreenState) -> Message {
-    match event.code {
-        KeyCode::Down => Message::SelectNext,
-        KeyCode::Char('j') => Message::SelectNext,
-        KeyCode::Up => Message::SelectPrev,
-        KeyCode::Char('k') => Message::SelectPrev,
-        KeyCode::Enter => Message::CommitSelected,
-        _ => Message::None,
+fn handle_log_screen_event(event: &KeyEvent, state: &crate::ui::model::LogScreenState) -> Message {
+    match state.mode {
+        Mode::List => match event.code {
+            KeyCode::Down => Message::SelectNext,
+            KeyCode::Char('j') => Message::SelectNext,
+            KeyCode::Up => Message::SelectPrev,
+            KeyCode::Char('k') => Message::SelectPrev,
+            KeyCode::Enter => Message::CommitSelected,
+            _ => Message::None,
+        },
+        Mode::Detail => match event.code {
+            KeyCode::Esc => Message::CommitDetailClosed,
+            _ => Message::None,
+        },
     }
 }
diff --git a/src/update.rs b/src/update.rs
index a590b37..b862239 100644
--- a/src/update.rs
+++ b/src/update.rs
@@ -13,7 +13,7 @@ use crate::{
     git::{model::RepositoryState, runner},
     message::Message,
     ui::model::{
-        BranchDialogState, CommandDialogState, CommitDetail, CommitDialogState, Dialog, Focus,
+        BranchDialogState, CommandDialogState, CommitDetail, CommitDialogState, Dialog, Mode,
         OperationLogKind, ProgressDialogState, Screen,
     },
 };
@@ -35,6 +35,7 @@ pub fn update(message: Message, app: &mut Application) -> Result<()> {
         Message::SelectPrev => select_prev(app),
         Message::CommitSelected => select_commit(app),
         Message::CommitDetailFetched(cd) => set_commit_detail(app, cd),
+        Message::CommitDetailClosed => close_commit_detail(app),
         _ => {}
     };
     Ok(())
"
        .to_string();
        let commit = Commit {
            hash: "369c43fd16fd6336ab8e582e81484b7d89214010".to_string(),
            parents: vec!["369c43fd16fd6336ab8e582e81484b7d89214010".to_string()],
            author: "Code Author".to_string(),
            time: "2026-08-15T17:22:18+09:00".to_string(),
            message: "feat: show more details in commit log".to_string(),
        };
        let commit_detail = parser::parse_diff(&output).expect("failed parse commit detail");
        let cnt = calc_commit_detail_row(&commit_detail, &commit);
        let len = log::create_commit_detail(&commit_detail, &commit).len();
        assert_eq!(cnt, len);
    }
}

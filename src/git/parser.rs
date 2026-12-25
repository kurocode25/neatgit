use color_eyre::eyre::{OptionExt, Result, bail};

use crate::git::model::{
    AnnotationTag, Branch, BranchType, Commit, CommitDetail, DiffFile, DiffLine, DiffLineKind,
    DiffStat, FileStatus, GitFile, Hunk, HunkHeader, LocalTag, Stash, TagType, Tagger,
};
use std::{
    io::{BufRead, Cursor, Read},
    path::PathBuf,
    vec,
};

// git stashの結果からStash配列を生成
pub fn parse_stash(output: String) -> Vec<Stash> {
    let mut stashes: Vec<Stash> = vec![];
    for line in output.lines() {
        let mut fields = line.split("|");
        stashes.push(Stash {
            id: fields.next().unwrap().to_string(),
            commit: fields.next().unwrap().to_string(),
            date: fields.next().unwrap().to_string(),
            author: fields.next().unwrap().to_string(),
            message: fields.next().unwrap().to_string(),
        });
    }
    stashes
}

fn parse_status_char(c: char) -> FileStatus {
    match c {
        '.' => FileStatus::Unmodified,
        'M' => FileStatus::Modified,
        'A' => FileStatus::Added,
        'D' => FileStatus::Deleted,
        'R' => FileStatus::Renamed,
        'C' => FileStatus::Copied,
        '?' => FileStatus::Untracked,
        'U' | 'u' => FileStatus::Conflicted,
        _ => FileStatus::Unmodified,
    }
}

fn split_git_status_line(line: &str, num_prefix_tokens: usize) -> Option<(Vec<&str>, &str)> {
    let mut tokens = Vec::new();
    let mut char_indices = line.char_indices().peekable();

    while tokens.len() < num_prefix_tokens {
        // Skip leading whitespace for this token
        while let Some(&(_, c)) = char_indices.peek() {
            if c.is_whitespace() {
                char_indices.next();
            } else {
                break;
            }
        }

        let start = match char_indices.peek() {
            Some(&(idx, _)) => idx,
            None => break,
        };

        // Consume until whitespace
        while let Some(&(_, c)) = char_indices.peek() {
            if !c.is_whitespace() {
                char_indices.next();
            } else {
                break;
            }
        }

        let end = match char_indices.peek() {
            Some(&(idx, _)) => idx,
            None => line.len(),
        };

        tokens.push(&line[start..end]);
    }

    if tokens.len() == num_prefix_tokens {
        // Porcelain v2では、最後のフィールドとパスの間にASCIIスペースが1つ入る。
        // パスの先頭にあるスペースを保持するため、その区切り文字だけを取り除く。
        if matches!(char_indices.peek(), Some(&(_, ' '))) {
            char_indices.next();
        }
        let rest_start = match char_indices.peek() {
            Some(&(idx, _)) => idx,
            None => line.len(),
        };
        Some((tokens, &line[rest_start..]))
    } else {
        None
    }
}

// git statusの出力をGitFileに変換する
pub fn parse_file(output: String) -> Vec<GitFile> {
    let mut files = Vec::new();
    let mut records = output.split('\0');
    while let Some(line) = records.next() {
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }

        // Determine line type by inspecting first character/token
        let first_char = line.chars().next();
        match first_char {
            Some('1') => {
                // Ordinary changed entries:
                // 1 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <path>
                if let Some((tokens, path)) = split_git_status_line(line, 8) {
                    let xy = tokens[1];
                    if xy.len() == 2 {
                        let mut chars = xy.chars();
                        let index_char = chars.next().unwrap();
                        let worktree_char = chars.next().unwrap();
                        files.push(GitFile {
                            path: PathBuf::from(path),
                            index_status: parse_status_char(index_char),
                            worktree_status: parse_status_char(worktree_char),
                        });
                    }
                }
            }
            Some('2') => {
                // Renamed or copied entries:
                // 2 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <X><score> <path><sep><origPath>
                if let Some((tokens, path)) = split_git_status_line(line, 9) {
                    let xy = tokens[1];
                    if !path.is_empty() && xy.len() == 2 {
                        let mut chars = xy.chars();
                        let index_char = chars.next().unwrap();
                        let worktree_char = chars.next().unwrap();
                        files.push(GitFile {
                            path: PathBuf::from(path),
                            index_status: parse_status_char(index_char),
                            worktree_status: parse_status_char(worktree_char),
                        });
                    }
                    // In porcelain v2 -z output, a rename/copy's original path
                    // is emitted as the next NUL-delimited record.
                    records.next();
                }
            }
            Some('u') => {
                // Unmerged entries:
                // u <xy> <sub> <m1> <m2> <m3> <mW> <h1> <h2> <h3> <path>
                if let Some((_, path)) = split_git_status_line(line, 10) {
                    files.push(GitFile {
                        path: PathBuf::from(path),
                        index_status: FileStatus::Conflicted,
                        worktree_status: FileStatus::Conflicted,
                    });
                }
            }
            Some('?') => {
                // Untracked entries:
                // ? <path>
                if let Some((_, path)) = split_git_status_line(line, 1) {
                    files.push(GitFile {
                        path: PathBuf::from(path),
                        index_status: FileStatus::Untracked,
                        worktree_status: FileStatus::Untracked,
                    });
                }
            }
            _ => {}
        }
    }
    files
}

pub fn parse_log(output: String) -> Vec<Commit> {
    let mut commits = Vec::new();
    for line in output.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('|').collect();
        if parts.len() < 5 {
            continue;
        }
        let hash = parts[0].to_string();
        let parents = parts[1].split_whitespace().map(|s| s.to_string()).collect();
        let author = parts[2].to_string();
        let time = parts[3].to_string();
        let message = parts[4..].join("|");

        commits.push(Commit {
            hash,
            parents,
            author,
            time,
            message,
        });
    }
    commits
}

pub fn parse_branch(output: String) -> Vec<Branch> {
    let mut branches = Vec::new();
    for line in output.split('\n') {
        let chunk: Vec<&str> = line.split('\0').collect();

        if chunk.len() != 5 {
            continue;
        }

        if !(chunk[0].starts_with("refs/heads/") || chunk[0].starts_with("refs/remotes/")) {
            continue;
        }

        let branch_type = if chunk[0].starts_with("refs/heads/") {
            BranchType::Local
        } else {
            BranchType::Remote
        };
        let name = chunk[1].to_string();
        let commit_hash = chunk[2].to_string();
        let symref = chunk[3];
        let is_head = chunk[4] == "*";
        if symref.is_empty() {
            branches.push(Branch {
                name,
                commit_hash,
                branch_type,
                is_head,
            });
        }
    }
    branches
}

/// git showの出力結果を解析しCommitDetailに変換
pub fn parse_diff(output: &str) -> Result<CommitDetail> {
    let mut state = State::MetaData;
    let mut current_file: Option<DiffFile> = None;
    let mut current_hunk: Option<Hunk> = None;
    let mut commit_detail: CommitDetail = CommitDetail::default();

    for line in output.lines() {
        match state {
            State::MetaData => {
                if line.starts_with("Commit:") {
                    commit_detail.hash = line
                        .strip_prefix("Commit:")
                        .ok_or_eyre("failed parse hash of commit")?
                        .trim()
                        .to_string();
                }
                if line.starts_with("Author:") {
                    commit_detail.author = line
                        .strip_prefix("Author:")
                        .ok_or_eyre("failed parse author of commit")?
                        .trim()
                        .to_string();
                }

                if line.starts_with("Email:") {
                    commit_detail.email = line
                        .strip_prefix("Email:")
                        .ok_or_eyre("failed parse email of commit")?
                        .trim()
                        .to_string();
                }

                if line.starts_with("Date:") {
                    commit_detail.date = line
                        .strip_prefix("Date:")
                        .ok_or_eyre("failed parse date of commit")?
                        .trim()
                        .to_string();
                }

                if line.starts_with("Subject:") {
                    commit_detail.message.subject = line
                        .strip_prefix("Subject:")
                        .ok_or_eyre("failed parse message of commit")?
                        .trim()
                        .to_string();
                }

                if line.starts_with("Message-body:") {
                    state = State::Message;
                }
            }
            State::Message => {
                // numstatの行が来たときの処理
                if is_numstat_line(line) {
                    // Message-bodyの解析の終了
                    // numstat解析直前の空行を削除する
                    commit_detail.message.bodys.pop();
                    state = State::NumSta;
                    commit_detail.stats.push(parse_stat(line)?);
                } else {
                    commit_detail.message.bodys.push(line.into());
                }
            }
            State::NumSta => {
                if line.starts_with("diff --git") {
                    state = State::File;
                    current_file = Some(DiffFile::default())
                } else if !line.is_empty() {
                    commit_detail.stats.push(parse_stat(line)?);
                }
            }
            State::File => {
                let _ = parse_diff_file(line, &mut state, &mut current_file, &mut current_hunk);
            }
            State::Hunk => {
                let _ = parse_hunk(
                    line,
                    &mut state,
                    &mut current_file,
                    &mut current_hunk,
                    &mut commit_detail,
                );
            }
        }
    }
    // 最終行を読み終えた後の処理
    if let Some(hunk) = current_hunk.take() {
        current_file.as_mut().ok_or_eyre("")?.hunks.push(hunk);
    }

    if let Some(file) = current_file.take() {
        commit_detail.files.push(file);
    }

    Ok(commit_detail)
}

/// ファイル画面用の解析
pub fn parse_patch(output: &str) -> Result<Vec<DiffFile>> {
    let mut state = State::File;
    let mut files: Vec<DiffFile> = vec![];
    let mut current_file: Option<DiffFile> = Some(DiffFile::default());
    let mut current_hunk: Option<Hunk> = None;
    for line in output.lines() {
        match state {
            State::File => {
                // バイナリ差分には Hunk がないため、次の diff ヘッダーで
                // 現在のファイルを確定させる必要がある。
                if line.starts_with("diff --git ")
                    && current_file.as_ref().is_some_and(has_diff_content)
                {
                    files.push(
                        current_file
                            .take()
                            .ok_or_eyre("failed unwrap current_file")?,
                    );
                    current_file = Some(DiffFile::default());
                }
                let _ = parse_diff_file(line, &mut state, &mut current_file, &mut current_hunk);
            }
            State::Hunk => {
                let _ = parse_diff_hunk(
                    line,
                    &mut state,
                    &mut current_file,
                    &mut current_hunk,
                    &mut files,
                );
            }
            _ => {}
        };
    }
    if let Some(hunk) = current_hunk.take() {
        current_file
            .as_mut()
            .ok_or_eyre("failed unwrap current_file")?
            .hunks
            .push(hunk);
    }

    if let Some(file) = current_file.take()
        && has_diff_content(&file)
    {
        files.push(file);
    }
    Ok(files)
}

fn has_diff_content(file: &DiffFile) -> bool {
    file.old_name.is_some()
        || file.new_name.is_some()
        || !file.index.is_empty()
        || file.new_file_mode.is_some()
        || file.is_binary
        || !file.hunks.is_empty()
}

fn is_numstat_line(line: &str) -> bool {
    let mut parts = line.split("\t");
    let add = parts.next();
    let del = parts.next();
    let name = parts.next();
    add.is_some() && del.is_some() && name.is_some()
}

#[derive(Debug, PartialEq)]
enum State {
    MetaData,
    Message,
    NumSta,
    File,
    Hunk,
}

fn parse_diff_file(
    line: &str,
    state: &mut State,
    current_file: &mut Option<DiffFile>,
    current_hunk: &mut Option<Hunk>,
) -> Result<()> {
    if let Some((old_name, new_name)) = parse_diff_header(line) {
        let file = current_file.as_mut().ok_or_eyre("")?;
        file.old_name = Some(old_name);
        file.new_name = Some(new_name);
    } else if let Some(mode) = line.strip_prefix("new file mode ") {
        let file = current_file.as_mut().ok_or_eyre("")?;
        file.old_name = None;
        file.new_file_mode = Some(mode.to_string());
    } else if line.starts_with("Binary files ") {
        current_file.as_mut().ok_or_eyre("")?.is_binary = true;
    } else if line.starts_with("@@ ") {
        *state = State::Hunk;
        // Hunkヘッダーの解析
        *current_hunk = Some(Hunk::new(parse_hunk_header(line)?));
    } else if line.starts_with("index ") {
        current_file.as_mut().ok_or_eyre("")?.index = line
            .strip_prefix("index ")
            .ok_or_eyre("failed parse hunk index")?
            .to_string();
    } else if line.starts_with("--- ") {
        if line
            .strip_prefix("--- ")
            .ok_or_eyre("failed parse hunk old file name")?
            == "/dev/null"
        {
            current_file.as_mut().ok_or_eyre("")?.old_name = None;
        } else {
            current_file.as_mut().ok_or_eyre("")?.old_name = Some(
                line.strip_prefix("--- a/")
                    .ok_or_eyre("faild parse hunk old file name")?
                    .to_string(),
            );
        }
    } else if line.starts_with("+++ ") {
        if line
            .strip_prefix("+++ ")
            .ok_or_eyre("failed parse hunk new file name")?
            == "/dev/null"
        {
            current_file.as_mut().ok_or_eyre("")?.new_name = None;
        } else {
            current_file.as_mut().ok_or_eyre("")?.new_name = Some(
                line.strip_prefix("+++ b/")
                    .ok_or_eyre("faild parse hunk new file name")?
                    .to_string(),
            );
        }
    }
    Ok(())
}

/// `diff --git a/path b/path` のパスを取り出す。
/// 現在の差分パーサーと同様、Git が引用しない通常のパスを対象とする。
fn parse_diff_header(line: &str) -> Option<(String, String)> {
    let body = line.strip_prefix("diff --git ")?;
    let (old_name, new_name) = body.split_once(" b/")?;
    Some((
        old_name.strip_prefix("a/")?.to_string(),
        new_name.to_string(),
    ))
}

/// git showのHunk解析用の関数
fn parse_hunk(
    line: &str,
    state: &mut State,
    current_file: &mut Option<DiffFile>,
    current_hunk: &mut Option<Hunk>,
    commit_detail: &mut CommitDetail,
) -> Result<()> {
    if line.starts_with("@@ ") {
        // 次のHunkへ移項: 現在のHunkは手放す
        if let Some(hunk) = current_hunk.take() {
            current_file.as_mut().ok_or_eyre("")?.hunks.push(hunk);
        }
        // 新規のHunkを生成
        *current_hunk = Some(Hunk::new(parse_hunk_header(line)?))
    } else if line.starts_with("diff --git ") {
        *state = State::File;
        // 既に作成されているHunkのプッシュ
        if let Some(hunk) = current_hunk.take() {
            current_file
                .as_mut()
                .ok_or_eyre("failed get current_file")?
                .hunks
                .push(hunk);
        }
        // 既に作成されているDiffFileのプッシュ
        if let Some(file) = current_file.take() {
            commit_detail.files.push(file);
        }

        *current_file = Some(DiffFile::default());
    } else {
        // 通常のHunk解析
        match line.as_bytes().first() {
            Some(b'+') => {
                current_hunk
                    .as_mut()
                    .ok_or_eyre("failed get current hunk")?
                    .lines
                    .push(DiffLine {
                        kind: DiffLineKind::Add,
                        text: line.to_string(),
                    });
            }
            Some(b'-') => {
                current_hunk
                    .as_mut()
                    .ok_or_eyre("failed get current hunk")?
                    .lines
                    .push(DiffLine {
                        kind: DiffLineKind::Delete,
                        text: line.to_string(),
                    });
            }
            Some(b' ') => {
                current_hunk
                    .as_mut()
                    .ok_or_eyre("failed get current hunk")?
                    .lines
                    .push(DiffLine {
                        kind: DiffLineKind::Context,
                        text: line.to_string(),
                    });
            }
            _ => {}
        }
    }
    Ok(())
}

/// File画面用のHunk解析関数
fn parse_diff_hunk(
    line: &str,
    state: &mut State,
    current_file: &mut Option<DiffFile>,
    current_hunk: &mut Option<Hunk>,
    files: &mut Vec<DiffFile>,
) -> Result<()> {
    if line.starts_with("@@ ") {
        // 次のHunkへ移項: 現在のHunkは手放す
        if let Some(hunk) = current_hunk.take() {
            current_file.as_mut().ok_or_eyre("")?.hunks.push(hunk);
        }
        // 新規のHunkを生成
        *current_hunk = Some(Hunk::new(parse_hunk_header(line)?))
    } else if line.starts_with("diff --git ") {
        *state = State::File;
        // 既に作成されているHunkのプッシュ
        if let Some(hunk) = current_hunk.take() {
            current_file
                .as_mut()
                .ok_or_eyre("failed get current_file")?
                .hunks
                .push(hunk);
        }
        // 既に作成されているDiffFileのプッシュ
        if let Some(file) = current_file.take() {
            files.push(file);
        }

        *current_file = Some(DiffFile::default());
    } else {
        // 通常のHunk解析
        match line.as_bytes().first() {
            Some(b'+') => {
                current_hunk
                    .as_mut()
                    .ok_or_eyre("failed get current hunk")?
                    .lines
                    .push(DiffLine {
                        kind: DiffLineKind::Add,
                        text: line.to_string(),
                    });
            }
            Some(b'-') => {
                current_hunk
                    .as_mut()
                    .ok_or_eyre("failed get current hunk")?
                    .lines
                    .push(DiffLine {
                        kind: DiffLineKind::Delete,
                        text: line.to_string(),
                    });
            }
            Some(b' ') => {
                current_hunk
                    .as_mut()
                    .ok_or_eyre("failed get current hunk")?
                    .lines
                    .push(DiffLine {
                        kind: DiffLineKind::Context,
                        text: line.to_string(),
                    });
            }
            _ => {}
        }
    }
    Ok(())
}

/// git numstatの解析
fn parse_stat(input: &str) -> Result<DiffStat> {
    let mut elements = input.split('\t');
    Ok(DiffStat {
        add: match elements.next() {
            Some(str) => {
                if str == "-" {
                    None
                } else {
                    Some(str.parse()?)
                }
            }
            None => None,
        },
        delete: match elements.next() {
            Some(str) => {
                if str == "-" {
                    None
                } else {
                    Some(str.parse()?)
                }
            }
            None => None,
        },
        name: elements.next().unwrap().to_string(),
    })
}

/// Hunk Headeの解析
fn parse_hunk_header(line: &str) -> Result<HunkHeader> {
    let line = line.strip_prefix("@@ ").ok_or_eyre("invalid hunk header")?;

    let (ranges, section) = line.split_once(" @@").ok_or_eyre("invalid hunk header")?;

    let mut ranges = ranges.split_whitespace();

    let old = ranges.next().ok_or_eyre("invalid hunk header")?;
    let new = ranges.next().ok_or_eyre("invalid hunk header")?;

    // old: "-10,7"
    // new: "+10,8"

    let (old_start, old_count) = parse_range(old)?;
    let (new_start, new_count) = parse_range(new)?;

    Ok(HunkHeader {
        old_start,
        old_count,
        new_start,
        new_count,
        section: (!section.is_empty()).then(|| section.trim_start().to_owned()),
    })
}

/// rengeの解析
fn parse_range(range: &str) -> Result<(usize, usize)> {
    let range = range
        .strip_prefix(['-', '+'])
        .ok_or_eyre("invalid hunk range")?;

    let mut parts = range.split(',');

    let start = parts.next().unwrap().parse()?;
    let count = parts.next().unwrap_or("1").parse()?;

    Ok((start, count))
}

/// バージョンの解析
pub fn parse_version(output: &str) -> Result<String> {
    let raw = output
        .split_whitespace()
        .nth(2)
        .ok_or_eyre("not found git version")?;

    let mut parts = raw.split('.');
    let major = parts
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or_eyre("invalid git version")?;
    let minor = parts
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or_eyre("invalid git version")?;
    let patch = parts
        .next()
        .map(|s| s.split('-').next().unwrap_or(s))
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);

    Ok(format!("{major}.{minor}.{patch}"))
}

pub fn parse_local_tags(output: &str) -> Result<Vec<LocalTag>> {
    let mut vec = vec![];
    for line in output.split("\n") {
        let chunk: Vec<&str> = line.split("\0").collect();

        if chunk.len() != 3 {
            continue;
        }

        let name = chunk[0].to_string();
        let target = chunk[1].to_string();
        let object_type = chunk[2].to_string();
        let tag_type = if object_type == "tag" {
            TagType::Annotated
        } else {
            TagType::LightWeight
        };
        vec.push(LocalTag {
            name,
            target,
            object_type,
            tag_type,
            annotation: None,
        });
    }
    Ok(vec)
}

pub fn parse_annotation_tag(output: &[u8]) -> Result<Vec<AnnotationTag>> {
    let mut header: String = String::new();
    let mut vec = vec![];
    let mut br = std::io::BufReader::new(output);
    while br.read_line(&mut header)? > 0 {
        // ヘッダーから本文のサイズを取得する
        let (oid, size) = parse_annotation_header(&header)?;
        let mut buffer = vec![0u8; size];
        br.read_exact(&mut buffer)?;

        let mut tag = AnnotationTag::default();
        let mut bufreader = std::io::BufReader::new(Cursor::new(buffer));
        loop {
            let mut line = String::new();
            bufreader.read_line(&mut line)?;
            if line == "\n" || line.is_empty() {
                break;
            }

            if line.starts_with("object ") {
                let oid = line.split_whitespace().last().ok_or_eyre("")?.to_string();
                tag.target = oid;
                continue;
            }

            if line.starts_with("type ") {
                let target_type = line.split_whitespace().last().ok_or_eyre("")?.to_string();
                tag.target_type = target_type;
                continue;
            }

            if line.starts_with("tag ") {
                let tag_name = line.split_whitespace().last().ok_or_eyre("")?.to_string();
                tag.tag = tag_name;
                continue;
            }

            if line.starts_with("tagger ") {
                tag.tagger = Some(parse_tagger(&line)?);
                continue;
            }
        }

        let mut message = String::new();
        bufreader.read_to_string(&mut message)?;
        tag.message = message;
        tag.oid = oid.to_string();

        vec.push(tag);

        let mut delimiter = [0u8; 1];
        br.read_exact(&mut delimiter)?;
        header.clear();
    }

    Ok(vec)
}

fn parse_annotation_header(header: &str) -> Result<(&str, usize)> {
    let arr = header.split_whitespace().collect::<Vec<&str>>();
    let oid = arr
        .first()
        .ok_or_eyre("failed to get oid from annotation header")?;
    let size: usize = arr
        .last()
        .ok_or_eyre("failed to get size from annotation header")?
        .parse()?;
    Ok((oid, size))
}

pub fn parse_tagger(output: &str) -> Result<Tagger> {
    let mut chunk: Vec<&str> = output.split_whitespace().collect();
    let Some(timezone) = chunk.pop() else {
        bail!("failed to parse timezone from tagger line");
    };
    let Some(ts) = chunk.pop() else {
        bail!("failed to parse timestamp from tagger line");
    };
    let timestamp = ts.parse::<i64>()?;
    let Some(email) = chunk.pop() else {
        bail!("failed to parse email from tagger line");
    };
    let timezone = timezone.to_string();
    let name = chunk
        .join(" ")
        .strip_prefix("tagger ")
        .ok_or_eyre("failed to parse name from tagger line")?
        .to_string();
    let email = email
        .strip_prefix("<")
        .and_then(|str| str.strip_suffix(">"))
        .ok_or_eyre("failed to parse email from tagger line")?
        .to_string();
    Ok(Tagger {
        name,
        email,
        timestamp,
        timezone,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::model::{DiffLineKind, FileStatus};
    use std::path::PathBuf;

    #[test]
    fn test_parse_annotation_tag() {
        let output = concat!(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa tag 146\n",
            "object 1111111111111111111111111111111111111111\n",
            "type commit\n",
            "tag v1.0.0\n",
            "tagger John Doe <john@example.com> 1760000000 +0900\n",
            "\n",
            "Release version 1.0.0\n",
            "\n",
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb tag 94\n",
            "object 2222222222222222222222222222222222222222\n",
            "type commit\n",
            "tag v2.0.0\n",
            "\n",
            "Release version 2.0.0\n",
            "\n",
        )
        .as_bytes();

        let tags: Vec<AnnotationTag> = parse_annotation_tag(&output).unwrap();
        assert_eq!(tags[0].target, "1111111111111111111111111111111111111111");
        assert_eq!(tags[0].target_type, "commit");
        assert_eq!(tags[0].tag, "v1.0.0");
        assert_eq!(tags[0].message, "Release version 1.0.0\n");
        assert_eq!(tags[1].target, "2222222222222222222222222222222222222222");
        assert_eq!(tags[1].target_type, "commit");
        assert_eq!(tags[1].tag, "v2.0.0");
        assert_eq!(tags[1].message, "Release version 2.0.0\n");
    }

    #[test]
    fn test_parse_annotation_header() {
        let header = "ebef555544c626d9f3cdf4e89c2b1612095308b5 tag 163".to_string();
        let (oid, size) = parse_annotation_header(&header).unwrap();
        assert_eq!(oid, "ebef555544c626d9f3cdf4e89c2b1612095308b5");
        assert_eq!(size, 163);
    }

    #[test]
    fn test_parse_local_tags() {
        let output = [
            "v0.1.0-alpha.1\0ebef555544c626d9f3cdf4e89c2b1612095308b5\0tag",
            "v0.1.0-alpha.2\0bddc14b8906e02a879dede2c34a26c18a5adcd37\0tag",
        ]
        .join("\n");
        let tags = parse_local_tags(&output).unwrap();
        assert_eq!(tags[0].name, "v0.1.0-alpha.1");
        assert_eq!(tags[0].target, "ebef555544c626d9f3cdf4e89c2b1612095308b5");
        assert_eq!(tags[0].tag_type, TagType::Annotated);

        assert_eq!(tags[1].name, "v0.1.0-alpha.2");
        assert_eq!(tags[1].target, "bddc14b8906e02a879dede2c34a26c18a5adcd37");
        assert_eq!(tags[1].tag_type, TagType::Annotated);
    }

    #[test]
    fn test_parse_tagger() {
        let output = "tagger Foo Bar <sample@example.com> 1797062428 +0900".to_string();
        let tagger = parse_tagger(&output).unwrap();
        assert_eq!(tagger.name, "Foo Bar");
        assert_eq!(tagger.email, "sample@example.com");
        assert_eq!(tagger.timestamp, 1797062428);
        assert_eq!(tagger.timezone, "+0900");
    }

    #[test]
    fn test_parse_log() {
        let output = "\
2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a|1f893e43b2f8a846c98c19959e8f192b67f1a8e8 1a23b5c6d7e8f90a1b2c3d4e5f6a7b8c9d0e1f2a|Kuro|Fri Jul 10 13:00:00 2026 +0900|Initial commit
1f893e43b2f8a846c98c19959e8f192b67f1a8e8||Kuro|Fri Jul 10 12:50:00 2026 +0900|First commit | test version\
".to_string();
        let commits = parse_log(output);
        assert_eq!(commits.len(), 2);

        assert_eq!(commits[0].hash, "2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a");
        assert_eq!(
            commits[0].parents,
            vec![
                "1f893e43b2f8a846c98c19959e8f192b67f1a8e8".to_string(),
                "1a23b5c6d7e8f90a1b2c3d4e5f6a7b8c9d0e1f2a".to_string()
            ]
        );
        assert_eq!(commits[0].author, "Kuro");
        assert_eq!(commits[0].time, "Fri Jul 10 13:00:00 2026 +0900");
        assert_eq!(commits[0].message, "Initial commit");

        assert_eq!(commits[1].hash, "1f893e43b2f8a846c98c19959e8f192b67f1a8e8");
        assert!(commits[1].parents.is_empty());
        assert_eq!(commits[1].author, "Kuro");
        assert_eq!(commits[1].time, "Fri Jul 10 12:50:00 2026 +0900");
        assert_eq!(commits[1].message, "First commit | test version");
    }

    #[test]
    fn test_parse_log_edge_cases() {
        // 不正な行、空行、足りない項目はスキップされること
        let output = "\
invalid_line_no_delimiters
hash|parents|author|time (missing message)
||||
a|b|c|d|
\
"
        .to_string();
        let commits = parse_log(output);
        // "||||" は5つのパートがあるのでパースされる (メッセージは空)
        // "a|b|c|d|" も5つのパートがあるのでパースされる (メッセージは空)
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].hash, "");
        assert_eq!(commits[0].message, "");
        assert_eq!(commits[1].hash, "a");
        assert_eq!(commits[1].message, "");
    }

    #[test]
    fn test_parse_branch() {
        let output = [
            "refs/heads/main\0main\0abc1234\0\0*",
            "refs/heads/develop\0develop\0def5678\0\0 ",
            "refs/heads/feature/login\0feature/login\0999aaaa\0\0 ",
            "",
        ]
        .join("\n");

        let branches = parse_branch(output);

        assert_eq!(branches.len(), 3);
        assert!(branches[0].is_head);
        assert_eq!(branches[0].name, "main");
        assert_eq!(branches[0].commit_hash, "abc1234");
        assert_eq!(branches[0].branch_type, BranchType::Local);

        assert!(!branches[1].is_head);
        assert_eq!(branches[1].name, "develop");
        assert_eq!(branches[1].commit_hash, "def5678");
        assert_eq!(branches[1].branch_type, BranchType::Local);

        assert!(!branches[2].is_head);
        assert_eq!(branches[2].name, "feature/login");
        assert_eq!(branches[2].commit_hash, "999aaaa");
        assert_eq!(branches[2].branch_type, BranchType::Local);
    }

    #[test]
    fn test_parse_branch_edge_cases() {
        // リモートブランチ、symref、不正フォーマット、対象外refの扱い
        let output = [
            "refs/heads/main\0main\01111111\0\0*",
            "refs/remotes/origin/HEAD\0origin/HEAD\01111111\0refs/remotes/origin/main\0 ",
            "refs/remotes/origin/main\0origin/main\02222222\0\0 ",
            "refs/tags/v1.0.0\0v1.0.0\03333333\0\0 ",
            "invalid_line_without_nul",
            "   ",
        ]
        .join("\n");
        let branches = parse_branch(output);
        assert_eq!(branches.len(), 2);
        assert!(branches[0].is_head);
        assert_eq!(branches[0].name, "main");
        assert_eq!(branches[0].commit_hash, "1111111");
        assert_eq!(branches[0].branch_type, BranchType::Local);

        assert!(!branches[1].is_head);
        assert_eq!(branches[1].name, "origin/main");
        assert_eq!(branches[1].commit_hash, "2222222");
        assert_eq!(branches[1].branch_type, BranchType::Remote);
    }

    #[test]
    fn test_parse_file() {
        let output = "\
# branch.oid 2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a
# branch.head main
# branch.upstream origin/main
# branch.ab +0 -0
1 .M N... 100644 100644 100644 2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a 2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a src/git/parser.rs
1 M. N... 100644 100644 100644 2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a 2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a src/git/model.rs
1 MM N... 100644 100644 100644 2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a 2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a src/git/command.rs
1 A. N... 100644 100644 100644 0000000000000000000000000000000000000000 2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a newfile.txt
1 D. N... 100644 100644 100644 2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a 0000000000000000000000000000000000000000 deleted.txt
2 R. N... 100644 100644 100644 2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a 2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a R100 renamed_dest.txt\trenamed_src.txt
u UU N... 100644 100644 100644 100644 2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a 2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a 2fca452bd97b4c2b9a7c36a6f6df602a647d6a4a conflicted.txt
? untracked.txt
? path with spaces.txt
! ignored.txt
"
        .replace('\n', "\0")
        .replace('\t', "\0");

        let files = parse_file(output);
        assert_eq!(files.len(), 9);

        assert_eq!(files[0].path, PathBuf::from("src/git/parser.rs"));
        assert_eq!(files[0].index_status, FileStatus::Unmodified);
        assert_eq!(files[0].worktree_status, FileStatus::Modified);

        assert_eq!(files[1].path, PathBuf::from("src/git/model.rs"));
        assert_eq!(files[1].index_status, FileStatus::Modified);
        assert_eq!(files[1].worktree_status, FileStatus::Unmodified);

        assert_eq!(files[2].path, PathBuf::from("src/git/command.rs"));
        assert_eq!(files[2].index_status, FileStatus::Modified);
        assert_eq!(files[2].worktree_status, FileStatus::Modified);

        assert_eq!(files[3].path, PathBuf::from("newfile.txt"));
        assert_eq!(files[3].index_status, FileStatus::Added);
        assert_eq!(files[3].worktree_status, FileStatus::Unmodified);

        assert_eq!(files[4].path, PathBuf::from("deleted.txt"));
        assert_eq!(files[4].index_status, FileStatus::Deleted);
        assert_eq!(files[4].worktree_status, FileStatus::Unmodified);

        assert_eq!(files[5].path, PathBuf::from("renamed_dest.txt"));
        assert_eq!(files[5].index_status, FileStatus::Renamed);
        assert_eq!(files[5].worktree_status, FileStatus::Unmodified);

        assert_eq!(files[6].path, PathBuf::from("conflicted.txt"));
        assert_eq!(files[6].index_status, FileStatus::Conflicted);
        assert_eq!(files[6].worktree_status, FileStatus::Conflicted);

        assert_eq!(files[7].path, PathBuf::from("untracked.txt"));
        assert_eq!(files[7].index_status, FileStatus::Untracked);
        assert_eq!(files[7].worktree_status, FileStatus::Untracked);

        assert_eq!(files[8].path, PathBuf::from("path with spaces.txt"));
        assert_eq!(files[8].index_status, FileStatus::Untracked);
        assert_eq!(files[8].worktree_status, FileStatus::Untracked);

        let empty_files = parse_file("".to_string());
        assert!(empty_files.is_empty());

        let invalid_files = parse_file("invalid line status\0 1 XY\0 2 R.".to_string());
        assert!(invalid_files.is_empty());
    }

    #[test]
    fn test_parse_stash() {
        let output = "\
stash@{0}|7c4dcea974c3c35ece3e4f46c36c2c7ccb56a834|2026-11-11|Author One|WIP on feature/app-state: 8665ff2 fixup! [WIP] 一時コミット
stash@{1}|e269fbaab8631d7b790752e1cec9756bcdf83577|2026-11-10|Author Two|On feature/app-state: 保管
".to_string();
        let stashes = parse_stash(output);
        assert_eq!(stashes.len(), 2);
        assert_eq!(stashes[0].id, "stash@{0}");
        assert_eq!(
            stashes[0].commit,
            "7c4dcea974c3c35ece3e4f46c36c2c7ccb56a834"
        );
        assert_eq!(stashes[0].date, "2026-11-11");
        assert_eq!(stashes[0].author, "Author One");
        assert_eq!(
            stashes[0].message,
            "WIP on feature/app-state: 8665ff2 fixup! [WIP] 一時コミット"
        );
        assert_eq!(stashes[1].id, "stash@{1}");
        assert_eq!(
            stashes[1].commit,
            "e269fbaab8631d7b790752e1cec9756bcdf83577"
        );
        assert_eq!(stashes[1].date, "2026-11-10");
        assert_eq!(stashes[1].author, "Author Two");
        assert_eq!(stashes[1].message, "On feature/app-state: 保管");
    }

    #[test]
    fn test_parse_diff() {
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

        let detail = parse_diff(&output).expect("parse_diff should succeed");
        assert_eq!(detail.hash, "369c43fd16fd6336ab8e582e81484b7d89214010");
        assert_eq!(detail.author, "Code Author");
        assert_eq!(detail.email, "sample@example.com");
        assert_eq!(detail.date, "2026-08-15T17:22:18+09:00");
        assert_eq!(
            detail.message.subject,
            "feat: show more details in commit log"
        );
        assert_eq!(detail.message.bodys[0], "- 各画面の状態のモデル作成");
        assert_eq!(detail.message.bodys[3], "");
        assert_eq!(detail.message.bodys.len(), 4);

        assert_eq!(detail.stats.len(), 5);
        assert_eq!(detail.stats[0].name, "src/input.rs");
        assert_eq!(detail.stats[0].add, Some(15));
        assert_eq!(detail.stats[0].delete, Some(9));
        assert_eq!(detail.stats[1].name, "src/message.rs");
        assert_eq!(detail.stats[1].add, Some(2));
        assert_eq!(detail.stats[1].delete, Some(0));
        assert_eq!(detail.stats[2].name, "src/ui/log.rs");
        assert_eq!(detail.stats[2].add, Some(93));
        assert_eq!(detail.stats[2].delete, Some(17));
        assert_eq!(detail.stats[3].name, "src/ui/model.rs");
        assert_eq!(detail.stats[3].add, Some(8));
        assert_eq!(detail.stats[3].delete, Some(1));
        assert_eq!(detail.stats[4].name, "src/update.rs");
        assert_eq!(detail.stats[4].add, Some(13));
        assert_eq!(detail.stats[4].delete, Some(7));

        assert_eq!(detail.files.len(), 2);

        // 1st file: src/input.rs
        let file1 = &detail.files[0];
        assert_eq!(file1.old_name.as_deref(), Some("src/input.rs"));
        assert_eq!(file1.new_name.as_deref(), Some("src/input.rs"));
        assert_eq!(file1.index, "a733d03..ea3707a 100644");
        assert_eq!(file1.hunks.len(), 2);

        let hunk1_1 = &file1.hunks[0];
        assert_eq!(hunk1_1.header.old_start, 4);
        assert_eq!(hunk1_1.header.old_count, 7);
        assert_eq!(hunk1_1.header.new_start, 4);
        assert_eq!(hunk1_1.header.new_count, 7);
        assert_eq!(hunk1_1.lines.len(), 8);
        assert_eq!(hunk1_1.lines[3].kind, DiffLineKind::Delete);
        assert_eq!(
            hunk1_1.lines[3].text,
            "-        BranchDialogState, CommandDialogState, CommitDialogState, Dialog, Screen, UiState,"
        );
        assert_eq!(hunk1_1.lines[4].kind, DiffLineKind::Add);
        assert_eq!(
            hunk1_1.lines[4].text,
            "+        BranchDialogState, CommandDialogState, CommitDialogState, Dialog, Mode, Screen, UiState,"
        );

        let hunk1_2 = &file1.hunks[1];
        assert_eq!(hunk1_2.header.old_start, 98);
        assert_eq!(hunk1_2.header.old_count, 14);
        assert_eq!(hunk1_2.header.new_start, 98);
        assert_eq!(hunk1_2.header.new_count, 20);

        // 2nd file: src/update.rs
        let file2 = &detail.files[1];
        assert_eq!(file2.old_name.as_deref(), Some("src/update.rs"));
        assert_eq!(file2.new_name.as_deref(), Some("src/update.rs"));
        assert_eq!(file2.index, "a590b37..b862239 100644");
        assert_eq!(file2.hunks.len(), 2);
    }

    #[test]
    fn test_parse_hunk_header() {
        let input =
            "@@ -18,17 +21,37 @@ pub fn render(frame: &mut Frame, app: &Application, area: Rect) {";
        if let Ok(header) = parse_hunk_header(input) {
            assert_eq!(header.old_start, 18);
            assert_eq!(header.old_count, 17);
            assert_eq!(header.new_start, 21);
            assert_eq!(header.new_count, 37);
            assert_eq!(
                header.section,
                Some(
                    "pub fn render(frame: &mut Frame, app: &Application, area: Rect) {".to_string()
                )
            );
        } else {
            assert!(false);
        }
    }

    #[test]
    fn test_parse_range() {
        let input = vec!["-18,17", "+21,37"];
        if let Ok((s, c)) = parse_range(input[0]) {
            assert_eq!(s, 18);
            assert_eq!(c, 17);
        }

        if let Ok((s, c)) = parse_range(input[1]) {
            assert_eq!(s, 21);
            assert_eq!(c, 37);
        }
    }

    #[test]
    fn test_parse_stat() {
        // case 1: text file
        let input = "13\t7\tsrc/update.rs";
        let stat = parse_stat(input).expect("failed parse diff stat");
        assert_eq!(stat.name, "src/update.rs");
        assert_eq!(stat.add, Some(13));
        assert_eq!(stat.delete, Some(7));

        // case 2: binary file
        let input = "-\t-\tsrc/image.jpeg";
        let stat = parse_stat(input).expect("failed parse diff stat");
        assert_eq!(stat.name, "src/image.jpeg");
        assert_eq!(stat.add, None);
        assert_eq!(stat.delete, None);
    }

    #[test]
    fn test_is_numstat_line() {
        let line = "13\t7\tsrc/update.rs";
        assert!(is_numstat_line(line));
        let line = "src/image.jpeg";
        assert!(!is_numstat_line(line));
    }

    #[test]
    fn test_parse_patch() {
        let output = "\
diff --git a/src/git/service.rs b/src/git/service.rs
index 3a293c0..c239e96 100644
--- a/src/git/service.rs
+++ b/src/git/service.rs
@@ -5,8 +5,8 @@ use color_eyre::eyre::Result;
 
 use crate::git::{
     command,
-    model::{CommitDetail, RepositoryState},
-    parser::{parse_branch, parse_diff, parse_file, parse_log, parse_stash},
+    model::{CommitDetail, DiffFile, RepositoryState},
+    parser::{parse_branch, parse_diff, parse_file, parse_log, parse_patch, parse_stash},
 };
 
 /// GitServiceの責務は
@@ -38,6 +38,16 @@ impl GitService {
         parse_diff(&command::show_commit(&self.root_path, hash)?)
     }
 
+    /// ファイルのDiff表示をDiffFileとして読み込む
+    pub fn load_unstaged_file_diff(&self, file_path: &str) -> Result<DiffFile> {
+        parse_patch(&command::show_unstaged_diff(&self.root_path, file_path)?)
+    }
+
+    /// indexに登録されたDiffを表示する
+    pub fn load_staged_file_diff(&self, file_path: &str) -> Result<DiffFile> {
+        parse_patch(&command::show_staged_diff(&self.root_path, file_path)?)
+    }
+
     // Gitで使える機能は以下に追加する
     // push
 
diff --git a/src/input.rs b/src/input.rs
index 917b452..787ba72 100644
--- a/src/input.rs
+++ b/src/input.rs
@@ -4,7 +4,8 @@ use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};
 use crate::{
     message::Message,
     ui::model::{
-        BranchDialogState, CommandDialogState, CommitDialogState, Dialog, FileScreenFocus, Mode, Screen, UiState
+        BranchDialogState, CommandDialogState, CommitDialogState, Dialog, FileScreenFocus, Mode,
+        Screen, UiState,
     },
 };
";
        let files = parse_patch(output).expect("failed parse patch");
        assert_eq!(files[0].old_name, Some("src/git/service.rs".to_string()));
        assert_eq!(files[1].old_name, Some("src/input.rs".to_string()));
    }

    #[test]
    fn test_parse_patch_new_binary_file() {
        let output = "\
diff --git a/image.png b/image.png
new file mode 100644
index 0000000..1234567
Binary files /dev/null and b/image.png differ
";

        let files = parse_patch(output).expect("parse binary patch");

        assert_eq!(files.len(), 1);
        assert_eq!(files[0].old_name, None);
        assert_eq!(files[0].new_name.as_deref(), Some("image.png"));
        assert_eq!(files[0].new_file_mode.as_deref(), Some("100644"));
        assert!(files[0].is_binary);
        assert!(files[0].hunks.is_empty());
    }

    #[test]
    fn test_parse_patch_keeps_consecutive_binary_files() {
        let output = "\
diff --git a/first.bin b/first.bin
index 1111111..2222222 100644
Binary files a/first.bin and b/first.bin differ
diff --git a/second.bin b/second.bin
index 3333333..4444444 100644
Binary files a/second.bin and b/second.bin differ
";

        let files = parse_patch(output).expect("parse binary patches");

        assert_eq!(files.len(), 2);
        assert_eq!(files[0].new_name.as_deref(), Some("first.bin"));
        assert_eq!(files[1].new_name.as_deref(), Some("second.bin"));
        assert!(files.iter().all(|file| file.is_binary));
    }

    #[test]
    fn test_parse_version() {
        assert_eq!(parse_version("git version 2.30.0").unwrap(), "2.30.0");
        assert_eq!(
            parse_version("git version 2.55.0.windows.5").unwrap(),
            "2.55.0"
        );
        assert_eq!(
            parse_version("git version 2.39.5 (Apple Git-154)").unwrap(),
            "2.39.5"
        );
    }
}

use std::path::PathBuf;

// Gitリポジトリのスナップショット
#[derive(Debug, Default)]
pub struct RepositoryState {
    pub root_path: std::path::PathBuf,
    pub branches: Vec<Branch>,
    pub commits: Vec<Commit>,
    pub remotes: Vec<String>,
    pub tags: Vec<LocalTag>,
    pub head: String,
    pub files: Vec<GitFile>,
    pub stashes: Vec<Stash>,
    pub operation_state: OperationState,
}

impl RepositoryState {
    /// 現在のHEADが指しているブランチを取得する
    pub fn current_branch(&self) -> Option<&Branch> {
        self.branches.iter().find(|b| b.is_head)
    }

    pub fn get_local_branches(&self) -> Vec<&Branch> {
        self.branches
            .iter()
            .filter(|branch| branch.branch_type == BranchType::Local)
            .collect()
    }

    pub fn get_remote_branches(&self) -> Vec<&Branch> {
        self.branches
            .iter()
            .filter(|branch| branch.branch_type == BranchType::Remote)
            .collect()
    }
}

#[derive(Debug, Default)]
pub struct Commit {
    pub hash: String,
    pub parents: Vec<String>,
    pub author: String,
    pub time: String,
    pub message: String,
}

impl Commit {
    pub fn is_merge(&self) -> bool {
        self.parents.len() > 1
    }
}

#[derive(Debug, Default)]
pub struct CommitDetail {
    pub hash: String,
    pub author: String,
    pub email: String,
    pub date: String,
    pub message: CommitMessage,
    pub stats: Vec<DiffStat>,
    pub files: Vec<DiffFile>,
}

#[derive(Debug, Default)]
pub struct CommitMessage {
    pub subject: String,
    pub bodys: Vec<String>,
}

#[derive(Debug)]
pub struct DiffStat {
    pub name: String,
    pub add: Option<usize>,
    pub delete: Option<usize>,
}

#[derive(Debug)]
pub struct Stash {
    pub id: String,
    pub commit: String,
    pub date: String,
    pub author: String,
    pub message: String,
}

#[derive(Debug)]
pub struct StashDetail {
    pub stash: Stash,
    pub files: Vec<GitFile>,
}

#[derive(Debug)]
pub struct Branch {
    pub name: String,
    pub commit_hash: String,
    pub branch_type: BranchType,
    pub is_head: bool,
}

#[derive(Debug)]
pub struct LocalTag {
    pub name: String,
    pub target: String,
    pub object_type: String,
    pub tag_type: TagType,
    pub annotation: Option<AnnotationTag>,
}

impl LocalTag {
    pub fn get_target(&self) -> &str {
        match self.tag_type {
            TagType::Lightweight => &self.target,
            TagType::Annotated => {
                if let Some(an) = &self.annotation {
                    &an.target
                } else {
                    &self.target
                }
            }
        }
    }

    pub fn get_target_type(&self) -> &str {
        match self.tag_type {
            TagType::Lightweight => &self.object_type,
            TagType::Annotated => {
                if let Some(an) = &self.annotation {
                    &an.target_type
                } else {
                    &self.object_type
                }
            }
        }
    }

    pub fn targets_tag(&self) -> bool {
        match self.tag_type {
            TagType::Lightweight => self.object_type == "commit",
            TagType::Annotated => {
                if let Some(an) = &self.annotation {
                    an.target_type == "commit"
                } else {
                    false
                }
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct AnnotationTag {
    pub oid: String,
    pub target: String,
    pub target_type: String,
    pub tag: String,
    pub message: String,
    pub tagger: Option<Tagger>,
}

#[derive(Debug)]
pub struct Tagger {
    pub name: String,
    pub email: String,
    pub timestamp: i64,
    pub timezone: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TagType {
    Lightweight,
    Annotated,
}

#[derive(Debug, PartialEq, Eq)]
pub enum BranchType {
    Local,
    Remote,
}

#[derive(Debug, Clone, Default)]
pub struct DiffFile {
    pub old_name: Option<String>,
    pub new_name: Option<String>,
    pub index: String,
    /// `new file mode` 行に含まれるファイルモード。
    pub new_file_mode: Option<String>,
    /// Git がバイナリ差分として扱ったファイルかどうか。
    pub is_binary: bool,
    pub hunks: Vec<Hunk>,
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct Hunk {
    pub header: HunkHeader,
    pub lines: Vec<DiffLine>,
}

impl Hunk {
    pub fn new(header: HunkHeader) -> Self {
        Self {
            header,
            lines: vec![],
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct HunkHeader {
    pub old_start: usize,
    pub old_count: usize,
    pub new_start: usize,
    pub new_count: usize,
    pub section: Option<String>,
}

#[derive(Debug)]
pub struct GitFile {
    pub path: PathBuf,
    pub index_status: FileStatus,
    pub worktree_status: FileStatus,
}

/// HunkのDiffの種類
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum DiffLineKind {
    Context,
    Add,
    Delete,
    Meta,
}

// Fileの状態
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileStatus {
    Unmodified,
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    Untracked,
    Conflicted,
}

// マージオプション
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeOption {
    Default,
    NoFf,
    Squash,
}

impl MergeOption {
    pub const ALL: [Self; 3] = [Self::Default, Self::NoFf, Self::Squash];

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::NoFf => "No fast-forward",
            Self::Squash => "Squash",
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }
}

/// Git操作の状態
#[derive(Debug, Default, Clone, Copy)]
pub enum OperationState {
    #[default]
    None,
    Merge,
    Rebase,
    CherryPick,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ResetMode {
    #[default]
    Mixed,
    Soft,
    Hard,
}

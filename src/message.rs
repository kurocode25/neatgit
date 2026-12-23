//! 各UIが発信するメッセージを定義するモジュール

use color_eyre::eyre::Error;
use crossterm::event::{Event, KeyEvent};

use crate::{
    git::{
        model::{Commit, CommitDetail, DiffFile},
        service::{RepositorySnapshot, ServiceResult},
    },
    ui::model::{CombineMode, Screen},
};

/// UIコンポーネントやイベントハンドラから発信されるメッセージ
#[derive(Debug)]
pub enum Message {
    // ──────────────────────────────
    // アプリケーション制御
    // ──────────────────────────────
    /// アプリケーションを終了する
    Quit,
    /// ターミナルからのイベント通知
    TerminalEvent(Event),
    /// 何もしない
    None,
    /// エラー アプリケーションのエラーでありGitの失敗には使用しない
    Error(Error),
    /// リサイズ
    Resize(u16, u16), // width x height
    /// スピナー制御用にTickを送信
    Tick,
    PrepareExecCommand(String),
    /// コマンド実行
    ExecCommand(String),

    // ──────────────────────────────
    // 画面ナビゲーション
    // ──────────────────────────────
    /// 指定した画面へ移動する
    NavigateTo(Screen),
    /// 次画面に遷移
    NextScreen,
    /// 前画面に遷移
    PrevScreen,

    // ──────────────────────────────
    // リスト・フォーカス操作
    // ──────────────────────────────
    /// リストの選択を1つ下へ移動する
    SelectNext,
    /// リストの選択を1つ上へ移動する
    SelectPrev,
    /// リストの選択を10つ下へ移動する
    JumpDown,
    /// リストの選択を10つ上へ移動する
    JumpUp,
    /// 複数選択しリストの選択を1つ下へ移動する
    MultiSelectNext,
    /// 複数選択しリストの選択を1つ上へ移動する
    MultiSelectPrev,
    /// フォーカスを左ペインへ移す
    FocusLeft,
    /// フォーカスを右ペインへ移す
    FocusRight,
    /// スクロールを1行下へ
    ScrollDown,
    /// スクロールを1行上へ
    ScrollUp,
    /// コミットが選択された
    CommitSelected,
    /// コミットの詳細取得の完了通知
    CommitDetailFetched(CommitDetail),
    /// 詳細ペインを閉じる
    DetailClosed,
    /// ファイルの選択
    FileSelected,
    /// ファイル選択の解除
    SelectionCleared,
    /// ファイルのDiffを取得した
    FileDiffFetched(Vec<DiffFile>),
    /// indexのファイルのDiffを取得した
    StagedFileDiffFetched(Vec<DiffFile>),
    /// コミットログを取得した
    CommitLogFetched(Vec<Commit>),
    /// ブランチの選択
    BranchSelected,
    /// 複数選択モードを解除
    ExitMultiSelectMode,
    /// Stashが選択された
    StashSelected,
    /// Stashのpatchを取得した
    StashPatchFetched(Vec<DiffFile>),

    // ──────────────────────────────
    // ダイアログ
    // ──────────────────────────────
    /// コマンドパレットを開く
    OpenCommandPalette,
    /// Helpダイアログを開く
    OpenHelpDialog,
    /// コミットダイアログを開く
    OpenCommitDialog(Operation),
    /// ブランチ作成ダイアログを開く
    OpenBranchCreateDialog,
    /// ブランチ削除ダイアログを開く
    OpenBranchDeleteDialog,
    /// ブランチ削除オプションを切り替える
    ToggleBranchDeleteOption,
    /// ブランチ削除を実行（確定）する
    ConfirmDeleteBranch,
    /// マージオプション選択ダイアログを開く
    OpenMergeDialog,
    /// プッシュ時のリモート選択ダイアログを開く
    OpenSelectRemoteDialog,
    /// 汎用の確認ダイアログを開く
    OpenConfirmDialog,
    /// 現在のダイアログを閉じる
    CloseDialog,
    /// コマンド入力を受けつける
    InputCommand(String),
    /// ブランチ名入力を受けつける
    InputBranchName(String),
    /// コミットコメント入力を受けつける
    InputCommitComment(String),
    /// テキストエリアの更新
    UpdateTextArea(KeyEvent),
    /// 確認画面にて受理された
    ConfrimDialogAccepted,
    /// Push確認画面にて受理された
    PushConfrimDialogAccepted,
    /// リモートが選択された
    RemoteSelected,
    /// リモートブランチが選択された
    RemoteBranchSelected,

    // ──────────────────────────────
    // Git 操作
    // ──────────────────────────────
    /// `git fetch` を実行する
    Fetch,
    /// `git pull` を実行する
    Pull,
    /// Upstreamの確認
    ConfirmUpstream {
        has_upstream: bool,
        operation: Operation,
    },
    /// `git push` を実行する
    Push {
        remote: String,
        branch_name: String,
        has_upstream: bool,
    },
    /// プッシュの準備
    PreparePush,
    /// リセット
    Reset,
    /// リセットの準備
    PrepareReset,
    /// Revertの確認ダイアログを準備する
    PrepareRevert,
    /// 選択コミットをrevertする
    Revert,
    /// コミットの結合
    Combine(CombineMode),
    /// コミットの結合の準備
    PrepareCombine,
    /// 選択中のブランチを現在のブランチへマージする
    Merge(String),
    /// ステージされた変更をコミットする（コミットメッセージ付き）
    Commit(String),
    /// ファイルをステージ（`git add`）する
    StageFile,
    /// ファイルをアンステージ（`git restore --staged`）する
    UnstageFile,
    /// ファイルのHunkのステージ/アンステージを切り替える
    /// リベースの準備
    PrepareRebase,
    /// リベース
    Rebase(String),
    ///
    /// # Arguments
    ///
    /// unstage: true / stage: false
    ToggleStage,
    /// Hunkごとの変更を破棄する
    DiscardHunkChanges {
        file: String,
        patch: String,
    },
    /// Hunkごとの変更を破棄の準備
    PrepareDiscardHunk,
    /// 変更を破棄する（`git restore`）
    DiscardChanges {
        file: String,
    },
    /// fileごとの変更を破棄の準備
    PrepareDiscardFile,
    /// スタッシュを保存する（`git stash save`）
    StashSave,
    /// 変更をスタッシュする（`git stash push`）
    StashPush,
    /// 選択中のスタッシュを適用する（`git stash pop`）
    StashPop,
    /// 選択中のスタッシュを適用する（`git stash apply`）
    StashApply,
    /// 選択中のスタッシュを削除する（`git stash drop`）
    StashDrop,
    /// タグの選択
    TagSelected,
    /// Cherry-pick
    CherryPick {
        hash: String,
    },
    PrepareStashApply,
    PrepareStashPop,
    PrepareStashDrop,
    PrepareStashSave,
    PrepareCherryPick,
    /// 選択中のブランチをチェックアウトする
    Switch,
    /// 選択中のブランチを削除する
    DeleteBranch,
    /// ブランチ作成
    CreateBranch(String),
    /// リポジトリの状態を再読み込みする
    Reload,
    /// コミットメッセージの修正
    Amend(String),
    /// リポジトリ読み込み完了
    RepositoryFetched(RepositorySnapshot),
    /// Git処理の終了通知
    GitFinished(ServiceResult, String),
    /// Git処理の失敗
    GitFailed(Error),
}

/// オペレーションの種類
#[derive(Debug, PartialEq, Eq, Clone, Copy, Default)]
pub enum Operation {
    #[default]
    Pull,
    Commit,
    Push,
    Fetch,
    RebaseSquash,
    Amend,
    StashPop,
    StashApply,
    StashDrop,
    StashSave,
}

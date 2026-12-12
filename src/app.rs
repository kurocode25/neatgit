// AppStateはアプリケーション全体のステータスを担当する

use std::{fs, path::PathBuf, sync::mpsc};

use color_eyre::eyre::{Result, bail};
use crossterm::{
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::DefaultTerminal;
use semver::Version;

use crate::{
    event,
    git::{
        command,
        model::RepositoryState,
        parser,
        service::{self, GitService},
    },
    input::event_to_message,
    message::Message,
    ui::{self, model::UiState},
    update::update,
};

// Config
#[derive(Debug)]
pub struct Config {
    pub editor: String,
    pub polling_interval: u64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            editor: "vi".to_string(),
            polling_interval: 260,
        }
    }
}

#[derive(Debug, Default)]
pub struct AppState {
    pub repo_state: RepositoryState,
    pub ui_state: UiState,
    pub is_quit: bool,
    pub temp_file_dir: PathBuf,
    pub config: Config,
}

#[derive(Debug)]
pub struct Application {
    pub app_state: AppState,
    pub git_service: GitService,
    pub sender: mpsc::Sender<Message>,
    pub receiver: mpsc::Receiver<Message>,
}

const SUPPORTED_GIT_VER: &str = "2.30.0";

/// クライアントの起動
pub fn run() -> Result<()> {
    // リポジトリのルートパスを取得
    let root_path = service::get_root_path()?;

    // git versionの確認
    let current_ver = Version::parse(&parser::parse_version(&command::version(&root_path)?)?)?;
    let supported_ver = Version::parse(SUPPORTED_GIT_VER)?;
    if current_ver < supported_ver {
        bail!(
            "Unspported Git version: {current_ver}. NeatGit requires Git {supported_ver} or later."
        );
    }

    // 一時ファイルを配置するDirを準備
    // TODO: temp_dirは日時を元に一意となる名前を自動生成する
    let base_dir = dotenvy::var("NEATGIT_BASE_DIR").unwrap_or("neatgit".to_string());
    let temp_file_dir = command::resolve_git_path(&root_path, &base_dir)?;
    let git_service = GitService::init(root_path);
    let (sender, receiver) = mpsc::channel::<Message>();
    let mut app_state = AppState::default();
    app_state.temp_file_dir = temp_file_dir;
    let app = Application {
        app_state,
        git_service,
        sender,
        receiver,
    };
    app.sender.send(Message::Reload)?; // Gitリポジトリの初期化処
    // イベントポーリングをスタート
    event::start_event_polling(100, app.sender.clone());

    //以下、ループ内でメッセージの受信とappの更新を行なう
    ratatui::run(|terminal| run_loop(terminal, app))?;

    Ok(())
}

/// loopを起動
fn run_loop(terminal: &mut DefaultTerminal, mut app: Application) -> Result<()> {
    while !app.app_state.is_quit {
        let message = match app.receiver.recv()? {
            // TerminalEventはメッセージに変換
            Message::TerminalEvent(e) => event_to_message(&e, &mut app.app_state.ui_state),
            msg => msg,
        };

        if let Message::ExecCommand(command) = message {
            execute_external_command(terminal, &mut app, command)?;
            continue;
        }

        // Tickを受信すると、その度に描画が走るのでそれを防ぐ
        if update(message, &mut app)? {
            terminal.draw(|frame| ui::render(frame, &mut app))?;
        }
    }
    Ok(())
}

/// 外部コマンドの実行
fn execute_external_command(
    terminal: &mut DefaultTerminal,
    app: &mut Application,
    command: String,
) -> Result<()> {
    // TUIの描画中断
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    // 外部コマンドの実行
    let res = command::execute_git_command(&command);
    if let Err(e) = res {
        app.app_state
            .ui_state
            .add_log(format!("Error: {}", e), ui::model::OperationLogKind::Error);
        println!("\nError occured! {}", e);
    }
    // キー入力の受付け
    println!("\nPress any key to return to NeatGit...");
    crossterm::event::read()?;
    // TUI描画の再開
    enable_raw_mode()?;
    execute!(terminal.backend_mut(), EnterAlternateScreen)?;
    terminal.clear()?;
    terminal.draw(|frame| ui::render(frame, app))?;
    Ok(())
}

/// エディターヘルパーとしてGitファイルを上書き
pub fn copy_file(from: &PathBuf, to: &PathBuf) -> Result<()> {
    fs::copy(from, to)?;
    Ok(())
}

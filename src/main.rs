pub mod app;
pub mod event;
pub mod file;
pub mod git;
pub mod input;
pub mod message;
pub mod ui;
pub mod update;

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use color_eyre::Result;

fn main() -> Result<()> {
    // 環境変数の読み込み
    dotenvy::dotenv().ok();

    let args = Args::parse();
    match args.command {
        None => {
            app::run()?;
        }
        Some(Commands::EditHelper { from, to }) => {
            app::copy_file(&from, &to)?;
        }
    };

    Ok(())
}

#[derive(Debug, Parser)]
#[command(version)]
struct Args {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    #[command(hide = true)]
    EditHelper { from: PathBuf, to: PathBuf },
}

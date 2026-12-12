use color_eyre::eyre::Result;
use neatgit::{
    git::{command, parser},
    ui::graph::Graph,
};

fn main() -> Result<()> {
    // 初期設定
    let root_path = command::root_path()?;
    let row_data = command::log(&root_path, None)?;
    let commits = parser::parse_log(row_data);
    let mut graph = Graph::default();
    for commit in commits.iter() {
        let glyphs = graph.create_glyphs(commit);
        println!(
            "{}          {}",
            glyphs
                .iter()
                .map(|glyph| glyph.shape.clone())
                .collect::<Vec<String>>()
                .join(""),
            &commit.hash[0..7]
        );
    }
    Ok(())
}

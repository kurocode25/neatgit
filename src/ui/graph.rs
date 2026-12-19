//! レーン表示のための処理を行なうGraph描画エンジンモジュール

use crate::git::model::Commit;

#[derive(Debug, Default, Clone)]
pub struct Cell {
    // コミットの種類
    pub is_commit: bool,
    pub is_root: bool,

    // 水平方向に伸びることが可能なエリア
    pub is_merge_row: bool,
    pub is_upward_path: bool,

    // 上下左右の接続
    pub connect_top: bool,
    pub connect_bottom: bool,
    pub connect_right: bool,
    pub connect_left: bool,

    // コーナー
    pub upward_corner: bool,
    pub marge_corner: bool,

    // コミットハッシュ
    pub commit_hash: Option<String>,

    // 配線の色番号
    pub color_index: usize,
}

impl Cell {
    pub fn has_hash(&self) -> bool {
        self.commit_hash.is_some()
    }

    pub fn new(parent_hash: Option<String>) -> Self {
        Cell {
            commit_hash: parent_hash,
            ..Default::default()
        }
    }

    pub fn set_hash(&mut self, hash: &str) {
        self.commit_hash = Some(hash.to_string());
    }
}

#[derive(Debug, Default)]
pub struct CommitRow {
    pub cells: Vec<Cell>,
}

impl CommitRow {
    pub fn count_hash(&self) -> usize {
        self.cells.iter().filter(|cell| cell.has_hash()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.count_hash() == 0
    }

    /// ハッシュからレーン位置を探す
    pub fn find_position_by_hash(&self, hash: &str) -> usize {
        for (index, cell) in self.cells.iter().enumerate() {
            if let Some(commit_hash) = &cell.commit_hash {
                if commit_hash as &str == hash {
                    return index;
                }
            }
        }
        self.cells.len()
    }

    /// 特定のハッシュのみをNoneに変換する
    pub fn remove_hash(&mut self, hash: &str) {
        for cell in self.cells.iter_mut() {
            if let Some(h) = &cell.commit_hash {
                if h == hash {
                    cell.commit_hash = None
                }
            }
        }
    }

    /// 空白のセルのポジションを取得
    pub fn find_empty_position(&self) -> usize {
        for (index, cell) in self.cells.iter().enumerate() {
            if !cell.has_hash() {
                return index;
            }
        }
        self.cells.len()
    }

    /// 空白のセルを右隣のハッシュで埋める
    pub fn fill_empty_cell(&mut self) {
        let Some(last) = self.cells.len().checked_sub(1) else {
            return;
        };

        for n in (0..last).rev() {
            if !self.cells[n].has_hash() {
                self.cells[n] = self.cells[n + 1].clone();
            }
        }
    }
}

#[derive(Debug)]
pub struct CommitView {
    pub commit: Commit,
    pub glyphs: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Graph {
    pub prev_row: CommitRow,
    pub current_row: CommitRow,
    pub next_row: CommitRow,
    pub lane_pos: usize,
    pub parents: Vec<String>,
}

#[derive(Debug)]
pub struct Glyph {
    pub shape: String,
    pub color: GraphColor,
}

impl Glyph {
    pub fn new(shape: &str, color: GraphColor) -> Self {
        Self {
            shape: shape.to_string(),
            color,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum GraphColor {
    Red,
    Blue,
    Green,
    Yellow,
    Magenta,
    Cyan,
    None,
}

impl From<usize> for GraphColor {
    fn from(index: usize) -> Self {
        let pallet: [GraphColor; 6] = [
            GraphColor::Magenta,
            GraphColor::Yellow,
            GraphColor::Cyan,
            GraphColor::Blue,
            GraphColor::Green,
            GraphColor::Red,
        ];
        pallet[index % pallet.len()]
    }
}

impl Graph {
    /// グラフ描画に必要なデータセットを作成する
    pub fn create_glyphs(&mut self, commit: &Commit) -> Vec<Glyph> {
        let cells = self.generate_cells(commit);
        let glyphs: Vec<Glyph> = cells.iter().map(|cell| self.cell_to_glyph(cell)).collect();
        glyphs
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// セルの生成
    fn generate_cells(&mut self, commit: &Commit) -> Vec<Cell> {
        self.regist_commit(commit);
        self.update_cell_state();
        let cells = self.current_row.cells.clone();
        self.advance_row();
        self.reduce_lane();
        cells
    }

    /// コミットを登録
    fn regist_commit(&mut self, commit: &Commit) {
        self.lane_pos = self.current_row.find_position_by_hash(&commit.hash);
        self.regist_parent(commit);
        // TODO: 重複削除・空白セル埋め
        // self.next_row.fill_empty_cell();
    }

    /// 親コミットを登録
    fn regist_parent(&mut self, commit: &Commit) {
        let parents = &commit.parents;
        self.parents = parents.to_vec();
        self.expand_lane();
        self.next_row.remove_hash(&commit.hash);
        for parent in parents {
            // next_rowにある登録予定のコミットのハッシュがあるセルを空にし親コミットを登録
            let empty_pos: usize = self.next_row.find_empty_position();
            if empty_pos < self.next_row.cells.len() {
                self.next_row.cells[empty_pos].set_hash(parent);
            } else {
                // 末尾に追加する場合は他の行も併せて拡張
                self.next_row
                    .cells
                    .push(Cell::new(Some(parent.to_string())));
                self.prev_row.cells.push(Cell::new(None));
                self.current_row.cells.push(Cell::new(None));
            }
        }
    }

    /// レーン数の拡張
    fn expand_lane(&mut self) {
        while self.lane_pos + self.parents.len() > self.current_row.cells.len() {
            self.prev_row.cells.push(Cell::new(None));
            self.current_row.cells.push(Cell::new(None));
            self.next_row.cells.push(Cell::new(None));
        }
    }

    /// レーン数の削減
    fn reduce_lane(&mut self) {
        let row = &mut self.current_row;
        let lane_size = row.cells.len();
        if let Some(last) = row.cells.last() {
            if !last.has_hash() && lane_size > 1 {
                row.cells.pop();
                self.prev_row.cells.pop();
                self.next_row.cells.pop();
            }
        }
    }

    /// セルの状態更新
    fn update_cell_state(&mut self) {
        let row = &mut self.current_row;

        mark_upward_path(row, self.lane_pos);
        mark_marge_path(row, self.lane_pos, &self.parents);

        for index in 0..row.cells.len() {
            row.cells[index].is_commit = self.lane_pos == index;
            row.cells[index].is_root = self.parents.is_empty();
            row.cells[index].connect_top = is_connect_top(&self.prev_row, row, index);
            row.cells[index].connect_bottom = is_connect_bottom(&self.next_row, row, index);
            row.cells[index].connect_left = is_connect_left(row, index);
            row.cells[index].connect_right = is_connect_right(row, index);
        }

        let merge_corner_pos = row.cells.iter().rposition(|cell| cell.marge_corner);
        let upward_corner_pos = row.cells.iter().rposition(|cell| cell.upward_corner);
        assign_color_indices(row, merge_corner_pos, upward_corner_pos);
    }

    fn cell_to_glyph(&self, cell: &Cell) -> Glyph {
        if cell.is_commit {
            if cell.is_merge_row {
                return Glyph::new(" ◉", GraphColor::Blue);
            }
            if cell.is_root {
                return Glyph::new(" ○", GraphColor::Blue);
            }
            return Glyph::new(" ￭", GraphColor::Blue);
        }
        if !cell.connect_top
            && cell.connect_bottom
            && cell.connect_left
            && !cell.connect_right
            && cell.is_merge_row
        {
            return Glyph::new("─╮", GraphColor::from(cell.color_index));
        }
        if cell.connect_top
            && !cell.connect_bottom
            && cell.connect_left
            && !cell.connect_right
            && cell.is_upward_path
        {
            return Glyph::new("─╯", GraphColor::from(cell.color_index));
        }
        if cell.connect_top
            && cell.connect_bottom
            && cell.connect_left
            && !cell.connect_right
            && cell.is_merge_row
            && cell.is_upward_path
        {
            return Glyph::new("─┤", GraphColor::from(cell.color_index));
        }
        if cell.connect_top
            && cell.connect_bottom
            && cell.connect_left
            && cell.connect_right
            && cell.is_upward_path
            && cell.is_merge_row
        {
            return Glyph::new("─┼", GraphColor::from(cell.color_index));
        }
        if cell.connect_top
            && cell.connect_bottom
            && cell.connect_left
            && cell.connect_right
            && (cell.is_merge_row || cell.is_upward_path)
        {
            return Glyph::new("─│", GraphColor::from(cell.color_index));
        }
        if !cell.connect_top && !cell.connect_bottom && cell.connect_left && cell.connect_right {
            return Glyph::new("──", GraphColor::from(cell.color_index));
        }
        if cell.connect_top && !cell.connect_bottom && cell.connect_right && cell.connect_left {
            return Glyph::new("─┴", GraphColor::from(cell.color_index));
        }
        if !cell.connect_top && cell.connect_bottom && cell.connect_right && cell.connect_left {
            return Glyph::new("─┬", GraphColor::from(cell.color_index));
        }
        if cell.connect_top && cell.connect_bottom && !cell.connect_right && !cell.connect_left {
            return Glyph::new(" │", GraphColor::from(cell.color_index));
        }
        Glyph::new("  ", GraphColor::None)
    }

    /// 行の世代交代を行なう
    fn advance_row(&mut self) {
        for (i, ((prev, current), next)) in self
            .prev_row
            .cells
            .iter_mut()
            .zip(self.current_row.cells.iter_mut())
            .zip(self.next_row.cells.iter())
            .enumerate()
        {
            *prev = current.clone();
            if (i == self.lane_pos && !self.parents.is_empty()) || !prev.has_hash() {
                *prev = next.clone();
            }
            *current = next.clone();
        }
    }
}

fn is_connect_top(prev_row: &CommitRow, row: &CommitRow, pos: usize) -> bool {
    if row.cells[pos].marge_corner {
        return false;
    }
    if let Some(cell) = prev_row.cells.get(pos) {
        if !cell.has_hash() {
            return false;
        }
    }
    true
}

fn is_connect_bottom(next_row: &CommitRow, row: &CommitRow, pos: usize) -> bool {
    if row.cells[pos].is_root {
        return false;
    }
    if let Some(cell) = next_row.cells.get(pos) {
        if !cell.has_hash() {
            return false;
        }
    }
    true
}

fn is_connect_right(row: &CommitRow, pos: usize) -> bool {
    if pos == row.cells.len() - 1 {
        return false;
    }

    if !(row.cells[pos].is_upward_path || row.cells[pos].is_merge_row) {
        return false;
    }

    if let Some(cell) = row.cells.get(pos + 1) {
        if cell.is_upward_path || cell.is_merge_row {
            return true;
        }
        if !cell.has_hash() {
            return false;
        }
    }

    false
}

fn is_connect_left(row: &CommitRow, pos: usize) -> bool {
    // 左端だった場合
    if pos == 0 {
        return false;
    }
    if let Some(cell) = row.cells.get(pos - 1) {
        if cell.is_upward_path || cell.is_merge_row {
            if cell.upward_corner || cell.marge_corner {
                return false;
            }
            return true;
        }
        if !cell.has_hash() {
            return false;
        }
    }

    false
}

/// コミットから立ち上りのルートに印をつける
fn mark_upward_path(row: &mut CommitRow, commit_pos: usize) {
    let commit_hash = &row.cells[commit_pos].commit_hash;
    let Some(pos) = row
        .cells
        .iter()
        .rposition(|cell| cell.commit_hash == *commit_hash)
    else {
        return;
    };

    if pos > commit_pos {
        for (n, cell) in row
            .cells
            .iter_mut()
            .enumerate()
            .take(pos + 1)
            .skip(commit_pos)
        {
            cell.is_upward_path = true;
            if n == pos {
                cell.upward_corner = true;
            }
        }
    }
}

/// マージコミットから水平に伸びるラインに印をつける
fn mark_marge_path(row: &mut CommitRow, commit_pos: usize, parents: &[String]) {
    if parents.len() > 1 {
        let size = row.cells.len();
        if commit_pos < size {
            for (n, cell) in row.cells.iter_mut().enumerate().take(size).skip(commit_pos) {
                cell.is_merge_row = true;
                // コーナー処理
                // マージコミットより右でハッシュを持たなければコーナー
                if n > commit_pos && !cell.has_hash() {
                    cell.marge_corner = true;
                    break;
                }
            }
        }
    }
}

/// 各セルの配色を決定する
fn assign_color_indices(
    row: &mut CommitRow,
    merge_corner_pos: Option<usize>,
    upward_path_corner: Option<usize>,
) {
    for n in 0..row.cells.len() {
        row.cells[n].color_index = n;

        if let Some(pos) = merge_corner_pos {
            if row.cells[n].is_merge_row {
                row.cells[n].color_index = pos;
            }
        }

        if let Some(pos) = upward_path_corner {
            if row.cells[n].is_upward_path {
                row.cells[n].color_index = pos;
            }
        }
    }
}

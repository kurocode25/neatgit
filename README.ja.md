# NeatGit

NeatGitはターミナル上で動作するシンプルで直感的な操作を目指した、Rust製のタブ式のTUI Gitクライアントです。

![neatgit screen shot](https://note.kurodigi.com/media/2026/neatgit.png)

## デモ

複数のコミットをまとめるデモです。

![commit combine demo](https://note.kurodigi.com/media/2026/fixup_demo.gif)

Hunkレベルでのindexへの登録・解除のデモ

![staging demo](https://note.kurodigi.com/media/2026/stage_demo.gif)

## NeatGitについて

### 特徴

- タブ式のシンプルで見やすい画面構成
- 複数のコミットを選択して統合できるCombine機能（Squash / Fixup）
- 日常的に使用するGit操作に絞ったシンプルな設計
- 任意のGitコマンドを実行できるコマンド入力機能
- 色分けされたコミットグラフによるログ表示
- リポジトリの状態を一目で確認できるステータス表示

### 名前の由来

Gitの操作を整理し直感的で使いやすいUI/UXを提供しようという思いで"NeatGit"と名付けました。

### なぜNeatGitを作ったのか？

私は`Tig`や`Lazygit`, `Gitui`などのTUI Gitクライアントのファンでした。それらのツールはもちろん素晴らしいものでしたが、私はより自分が直感的にコミットをまとめたり、Hunkのステージ／アンステージ操作がしやすい自分のためのTUI Gitクライアントを生み出すチャレンジをしてみたいと思いました。タブ式の画面構成を採用しキーバインドを覚えなくても常にガイドが表示されるようにしました。

## 必須環境

- Rust 1.85.0以降（2024 edition）
- Git 2.30以降
- カラー表示をサポートしたターミナルエミュレータ

## 動作環境

現在、Linux環境でのみ動作確認を行っています。

WindowsおよびmacOSでの動作は未検証です。

## 既知の問題

- Neovimの組み込みターミナルでCJK文字（漢字など）を表示すると、
  レンダリングが崩れる場合があります。
  現時点では原因を特定できていません。
  回避策として、tmuxを介してNeatGitを実行すると正常に表示されます。

## ビルド・インストール

NeatGitはCargoで管理されているプロジェクトです。`cargo build`コマンドでビルドしてください。

```bash
git clone https://github.com/kurocode25/neatgit.git
cd neatgit
cargo build --release
```

`target/release/neatgit`に実行ファイルが作成されます。

cargo経由でシステムにインストールする場合は以下コマンドを実行してください。

```
cd neatgit
cargo install --path .
```

## 使い方

### 起動

システムにインストール済みの場合は以下コマンドで起動できます。

```
neatgit
```

### ヘルプ表示

```
neatgit --help
```

### バージョン表示

```
neatgit --version
```

## キーバインド

キーバインドはVimライクな操作を採用しVimに慣れた人が直感的に操作できるようになっています。

### カーソル操作

|Key|Action|
|---|---|
|k / up|カーソルを上に移動|
|j / down|カーソルを下に移動|
|Ctrl + u / PageUp|カーソルを上にジャンプ|
|Ctrl + d / PageDown|カーソルを下にジャンプ|


### グローバル操作

|Key|Action|
|---|---|
|1 - 4|各画面（1: Log / 2: File / 3: Branch / 4: Stash）へ切り替え|
|Tab|次の画面へ切り替え|
|R|リロード|
|F|git fetch|
|P|git push|
|L|git pull|
|:|コマンド入力|
|?|ヘルプを開く|
|q|終了|

### Log画面

#### 一覧表示

|Key|Action|
|---|---|
|Enter|選択したコミットの詳細を表示|
|e|選択したコミットのメッセージを編集（Amend / Reword）|
|r|選択したコミットまでリセット（Mixed / Soft / Hard）|
|v|選択したコミットをリバート|
|J / Shift + down|下方向に複数選択（複数選択モードへ移行）|
|K / Shift + up|上方向に複数選択（複数選択モードへ移行）|

#### 詳細表示

|Key|Action|
|---|---|
|Esc|詳細表示を閉じる|

#### 複数選択モード

|Key|Action|
|---|---|
|J / Shift + down|下方向に選択範囲を変更|
|K / Shift + up|上方向に選択範囲を変更|
|c|選択したコミットを統合（Squash / Fixup）|
|Esc|複数選択モードを終了|

### File画面

#### Filesペイン

|Key|Action|
|---|---|
|Enter|Hunkビューへフォーカス移動|
|u|選択したファイルのステージ / アンステージを切り替え|
|c|コミットメッセージ入力ダイアログを開く|
|s|変更をスタッシュに保存|
|!|選択したファイルのワークツリー上の変更を破棄|

#### Unstaged Hunksペイン

|Key|Action|
|---|---|
|u|選択中のHunkをステージ（バイナリの場合はファイル単位）|
|!|選択中のHunkの変更を破棄|
|Ctrl + l|Staged Hunksペインへフォーカス移動|
|Esc|Filesペインへ戻る|

#### Staged Hunksペイン

|Key|Action|
|---|---|
|u|選択中のHunkをアンステージ（バイナリの場合はファイル単位）|
|Ctrl + h|Unstaged Hunksペインへフォーカス移動|
|Esc|Filesペインへ戻る|

### Branch画面

#### 一覧表示

|Key|Action|
|---|---|
|Enter|選択したブランチのコミットログを表示|
|s|選択したブランチへ切り替え（git switch）|
|n|新規ブランチを作成|
|m|選択したブランチをマージ|
|b|選択したブランチへリベース|
|d|選択したブランチを削除|

#### 詳細表示（コミットログ）

|Key|Action|
|---|---|
|c|選択したコミットを現在のブランチへチェリーピック|
|Esc|詳細表示を閉じる|

### Stash画面

※ Stash画面の移動は `j` / `k`（および `Ctrl + u` / `PageUp`、`Ctrl + d` / `PageDown`）で行います。

#### 一覧表示

|Key|Action|
|---|---|
|Enter|選択したスタッシュのパッチ（詳細）を表示|
|a|選択したスタッシュを適用（git stash apply）|
|p|選択したスタッシュを適用して削除（git stash pop）|
|d|選択したスタッシュを削除（git stash drop）|

#### 詳細表示

|Key|Action|
|---|---|
|Esc|詳細表示を閉じる|

### 各ダイアログでの操作

|Key|Action|
|---|---|
|Enter|選択 / 実行|
|Esc|ダイアログを閉じる|
|k / Up|上に移動|
|j / Down|下に移動|

## 設計思想

Gitで多くのユーザーが日常的に使う操作に絞りシンプルな操作体系になるように設計しました。Gitのすべての機能を満足するようにはできていません。`NeatGit`がカバーできない操作についてはコマンド入力をサポートすることで任意のGit操作をすることが可能になっています。画面構成はできるだけシンプルになるように心がけカテゴリーごとにタブ表示するようにしました。

## プロジェクトの状態

NeatGitは現在alpha版として開発中です。
画面構成や仕様は今後変更される可能性があります。

また、Gitの操作にはコミットやファイルの変更を失う可能性があるものも含まれます。
各操作の内容を確認したうえで使用してください。

## Contributing

現在、Pull Requestによるコードの変更は受け付けていません。
不具合の報告や機能提案については、GitHub Issuesをご利用ください。

詳細は[CONTRIBUTING.md](CONTRIBUTING.md)をご覧ください。

## ライセンス

NeatGitは[MIT](LICENCE)のライセンスで配布されています。

## 著者

[Kuro_CODE25](https://github.com/kurocode25)


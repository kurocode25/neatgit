# NeatGit

NeatGit is a tab-based TUI Git client for the terminal, designed to be simple and intuitive to use.

![neatgit screen shot](https://note.kurodigi.com/media/2026/neatgit.png)

## Demo

A demo of combining multiple commits.

![commit combine demo](https://note.kurodigi.com/media/2026/fixup_demo.gif)

Hunk-level staging and unstaging demo

![staging demo](https://note.kurodigi.com/media/2026/stage_demo.gif)

## About NeatGit

### Features

- A simple, easy-to-read tab-based interface
- A Combine feature for selecting and combining multiple commits (Squash / Fixup)
- A streamlined design focused on everyday Git operations
- A command input feature for running arbitrary Git commands
- Log display with a color-coded commit graph
- A status display that lets you see the repository state at a glance

### Origin of the Name

The name "NeatGit" reflects the goal of organizing Git operations and providing an intuitive, easy-to-use UI/UX.

### Why I Created NeatGit

I was a fan of TUI Git clients such as `Tig`, `Lazygit`, and `Gitui`. These tools are excellent, but I wanted to challenge myself to create a TUI Git client for my own use—one that would make it more intuitive to combine commits and stage or unstage hunks. I chose a tab-based layout and made sure that guidance is always visible, so users don't have to memorize key bindings.

## Requirements

- Rust 1.85.0 or later (Rust 2024 edition)
- Git 2.30 or later
- A terminal emulator with color support

## Platform Support

Currently, NeatGit has only been tested on Linux.

Windows and macOS support has not been verified.

## Known Issues

- Rendering issues may occur when displaying CJK characters
  in Neovim's built-in terminal.
  The cause has not yet been identified.
  As a workaround, running NeatGit inside tmux resolves this issue.

## Build and Install

NeatGit is a Cargo-managed project. Build it with `cargo build`:

```bash
git clone https://github.com/kurocode25/neatgit.git
cd neatgit
cargo build --release
```

The executable will be created at `target/release/neatgit`.

To install NeatGit on your system through Cargo, run:

```
cd neatgit
cargo install --path .
```

## Usage

### Launch

If NeatGit is installed on your system, launch it with:

```
neatgit
```

### Show Help

```
neatgit --help
```

### Show Version

```
neatgit --version
```

## Key Bindings

Key bindings follow a Vim-like style, making the interface intuitive for people familiar with Vim.

### Cursor Navigation

|Key|Action|
|---|---|
|k / up|Move cursor up|
|j / down|Move cursor down|
|Ctrl + u / PageUp|Jump up|
|Ctrl + d / PageDown|Jump down|

### Global Actions

|Key|Action|
|---|---|
|1 - 4|Switch to a screen (1: Log / 2: File / 3: Branch / 4: Stash)|
|Tab|Switch to the next screen|
|R|Reload|
|F|git fetch|
|P|git push|
|L|git pull|
|:|Enter a command|
|?|Open Help|
|q|Quit|

### Log Screen

#### List View

|Key|Action|
|---|---|
|Enter|Show details for the selected commit|
|e|Edit the selected commit message (Amend / Reword)|
|r|Reset to the selected commit (Mixed / Soft / Hard)|
|v|Revert the selected commit|
|J / Shift + down|Extend the selection downward (enter multi-select mode)|
|K / Shift + up|Extend the selection upward (enter multi-select mode)|

#### Detail View

|Key|Action|
|---|---|
|Esc|Close the detail view|

#### Multi-select Mode

|Key|Action|
|---|---|
|J / Shift + down|Adjust the selection downward|
|K / Shift + up|Adjust the selection upward|
|c|Combine the selected commits (Squash / Fixup)|
|Esc|Exit multi-select mode|

### File Screen

#### Files Pane

|Key|Action|
|---|---|
|Enter|Move focus to the Hunk view|
|u|Toggle staging for the selected file|
|c|Open the commit message dialog|
|s|Save changes to a stash|
|!|Discard changes to the selected file in the working tree|

#### Unstaged Hunks Pane

|Key|Action|
|---|---|
|u|Stage the selected hunk (the whole file for binary files)|
|!|Discard changes in the selected hunk|
|Ctrl + l|Move focus to the Staged Hunks pane|
|Esc|Return to the Files pane|

#### Staged Hunks Pane

|Key|Action|
|---|---|
|u|Unstage the selected hunk (the whole file for binary files)|
|Ctrl + h|Move focus to the Unstaged Hunks pane|
|Esc|Return to the Files pane|

### Branch Screen

#### List View

|Key|Action|
|---|---|
|Enter|Show the commit log for the selected branch|
|s|Switch to the selected branch (`git switch`)|
|n|Create a new branch|
|m|Merge the selected branch|
|b|Rebase onto the selected branch|
|d|Delete the selected branch|

#### Detail View (Commit Log)

|Key|Action|
|---|---|
|c|Cherry-pick the selected commit onto the current branch|
|Esc|Close the detail view|

### Stash Screen

Navigate the Stash screen with `j` / `k` (or `Ctrl + u` / `PageUp` and `Ctrl + d` / `PageDown`).

#### List View

|Key|Action|
|---|---|
|Enter|Show the patch (details) for the selected stash|
|a|Apply the selected stash (`git stash apply`)|
|p|Apply and remove the selected stash (`git stash pop`)|
|d|Delete the selected stash (`git stash drop`)|

#### Detail View

|Key|Action|
|---|---|
|Esc|Close the detail view|

### Dialog Actions

|Key|Action|
|---|---|
|Enter|Select / Execute|
|Esc|Close the dialog|
|k / Up|Move up|
|j / Down|Move down|

## Design Philosophy

NeatGit is designed around a simple set of controls focused on the Git operations many users perform every day. It does not aim to support every Git feature. For operations that NeatGit does not cover, command input lets you run arbitrary Git commands. The interface is kept as simple as possible, with operations grouped into tabs by category.

## Project Status

NeatGit is currently under development as an alpha release. The interface and specifications may change in the future.

Some Git operations may result in the loss of commits or file changes. Review what each operation does before using it.

## Contributing

Code contributions through pull requests are not currently accepted. Please use GitHub Issues to report bugs or suggest features.

See [CONTRIBUTING.md](CONTRIBUTING.md) for details.

## License

NeatGit is distributed under the [MIT License](LICENSE).

## Author

[Kuro_CODE25](https://github.com/kurocode25)


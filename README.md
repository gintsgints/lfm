![Build](https://github.com/gintsgints/lfm/actions/workflows/rust.yml/badge.svg)
![License](https://img.shields.io/github/license/gintsgints/lfm)
![Version](https://img.shields.io/github/v/release/gintsgints/lfm)
[![Built With Ratatui](https://img.shields.io/badge/Built_With_Ratatui-000?logo=ratatui&logoColor=fff)](https://ratatui.rs/)
![Stars](https://img.shields.io/github/stars/gintsgints/lfm)

# lfm — Lazy File Manager

A fast, keyboard-driven TUI file manager built in Rust, inspired by two-panel file managers like Midnight Commander.

## Features

- Single-panel file browser with vim-style navigation
- Copy and move files/directories — open a second panel to pick a destination
- Overwrite confirmation before a copy or move clobbers an existing file or directory
- Multi-item selection with shift-select
- Live filter (`/`) to narrow directory listings
- Pinned directories for quick access
- Navigate to any path instantly with `g` (supports `~` expansion)
- Create files and directories with full path support (`test/a/b.txt`)
- Delete files and directories with confirmation
- Toggleable viewer panel (`v`) that follows the file list — syntax-aware text, inline image rendering, ZIP archive listings, and a hex view for binary files
- Search inside the viewer (`/`, then `n` / `Shift+N`), a fullscreen viewer (`f`), and a file info header (`i`) — default application, size, dates
- Embedded shell panel (`t`) at the bottom of the window, started in the directory being browsed
- Open items in `$EDITOR` or with the default application
- Sort by name, date modified, extension, or size
- Zip selected items; extract `.zip` and `.tar.gz` archives
- Recursive content search (`s`) with results updating as you type
- Fuzzy-find files by name (`f`)
- File mask beside the search query (`*.rs`, `src/**/*.rs`) to limit what either search looks at
- User-defined preset commands (`x`) — run any shell command on the selection, with optional `{input}` prompt and an optional shortcut key per preset
- Error popup for failed file operations
- Mouse drag selects text within one panel and copies it to the clipboard (OSC 52)
- Nerd Font icons in the file list
- Catppuccin Mocha colour theme by default, customisable via `~/.config/lfm/colors.json`
- Persists pinned directories across sessions
- Exits to the active directory via a shell wrapper

## Requirements

lfm uses [Nerd Font](https://www.nerdfonts.com/) icons in the file list. Your terminal must use a Nerd Font patched typeface, otherwise icons render as placeholder boxes.

**Install a Nerd Font:**

- **macOS (Homebrew):**
  ```bash
  brew install --cask font-jetbrains-mono-nerd-font
  ```
  Then set your terminal font to *JetBrainsMono Nerd Font* (or whichever you installed).

- **Linux:**  
  Download a font from [nerdfonts.com/font-downloads](https://www.nerdfonts.com/font-downloads), unzip into `~/.local/share/fonts/`, then run `fc-cache -fv`.

- **Windows:**  
  Download and install from [nerdfonts.com/font-downloads](https://www.nerdfonts.com/font-downloads), then select the font in your terminal emulator settings.

## Installation

### Prebuilt binaries

Every tagged release attaches an archive per platform, plus a `checksums.txt`
covering all of them:

| Platform | Archive |
|----------|---------|
| Linux x86_64 (glibc) | `lfm-<version>-x86_64-unknown-linux-gnu.tar.gz` |
| Linux x86_64 (static, any distro) | `lfm-<version>-x86_64-unknown-linux-musl.tar.gz` |
| Linux arm64 | `lfm-<version>-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Apple silicon | `lfm-<version>-aarch64-apple-darwin.tar.gz` |
| macOS Intel | `lfm-<version>-x86_64-apple-darwin.tar.gz` |
| Windows x86_64 | `lfm-<version>-x86_64-pc-windows-msvc.zip` |

```bash
version=0.12.0
target=x86_64-unknown-linux-gnu
base="https://github.com/gintsgints/lfm/releases/download/v$version"
curl -LO "$base/lfm-$version-$target.tar.gz"
curl -LO "$base/checksums.txt"
sha256sum --ignore-missing -c checksums.txt
tar xzf "lfm-$version-$target.tar.gz"
install -m755 lfm ~/.local/bin/lfm   # or anywhere on your $PATH
```

### From source

```bash
cargo install --git https://github.com/gintsgints/lfm --locked
```

or build the checkout directly:

```bash
cargo build --release
# copy target/release/lfm somewhere on your $PATH
```

Building needs Rust 1.88 or newer.

## Shell integration (cd on exit)

Add to `~/.zshrc` (or `~/.bashrc`):

```zsh
lfm() {
  local tmp
  tmp=$(mktemp)
  LFM_CHOOSEDIR="$tmp" command lfm "$@"
  local dir
  dir=$(cat "$tmp")
  rm -f "$tmp"
  [[ -n "$dir" && -d "$dir" ]] && cd "$dir"
}
```

## Keybindings

### Navigation

| Key | Action |
|-----|--------|
| `j` / `↓` | Move down |
| `k` / `↑` | Move up |
| `h` / `←` | Go to parent directory |
| `l` / `→` / `Enter` | Enter directory |
| `Tab` | Next panel |
| `Shift+Tab` | Previous panel |

### Selection

| Key | Action |
|-----|--------|
| `J` / `Shift+↓` | Mark item and move down |
| `K` / `Shift+↑` | Mark item and move up |
| `Esc` | Clear selection |

### File operations

| Key | Action |
|-----|--------|
| `r` | Rename current item |
| `g` | Go to path (supports `~`) |
| `n` | Create file or directory (end path with `/` for directory) |
| `d` | Delete selected or current item (with confirmation) |
| `c` | Copy selected or current item — opens destination panel, `C` with rename before |
| `m` | Move selected or current item — opens destination panel, `M` with rename before |
| `v` | Toggle the viewer panel on the right (see [Viewer panel](#viewer-panel)) |
| `t` | Open a shell panel at the bottom (see [Terminal panel](#terminal-panel)) |
| `e` | Open selected item in `$EDITOR` |
| `o` | Open with default application |
| `x` | Run a preset command on the selection (see [Preset commands](#preset-commands)) |
| `S` | Cycle sort order: name → date → ext → size |
| `z` | Zip selected or current item(s) |
| `u` | Extract `.zip` or `.tar.gz` archive |
| `s` | Search file contents recursively in current directory |
| `f` | Fuzzy-find files by name in current directory |

### Filter

| Key | Action |
|-----|--------|
| `/` | Enter filter mode |
| `←` / `→` | Move the cursor within the filter |
| `Enter` | Close filter, show full list, keep cursor on the entry |
| `↓` | Lock filter and move to file list |
| `/` (filter locked) | Re-enter the filter to keep editing it |
| `Tab` / `Shift+Tab` | Close filter, keep cursor on the entry, switch panel |
| `Esc` | Clear filter |

### Pinned directories

| Key | Action |
|-----|--------|
| `p` | Open pinned panel |
| `p` (in panel) | Pin current or selected directory |
| `Enter` / `Space` | Navigate to pinned directory |
| `d` (in panel) | Delete pinned directory |
| `Esc` | Close pinned panel |

### Copy mode

A bar above the destination panel spells out the target path the transfer will
land in; a path too long for the panel keeps its tail.

| Key | Action |
|-----|--------|
| `c` | Start copy — right panel opens where the last copy or move went, else at current directory |
| `h/l/j/k` | Navigate destination panel to the target folder |
| `Enter` | Confirm copy into the folder shown in the destination panel |
| `Esc` | Cancel copy |

### Move mode

The destination panel carries the same target-path bar as copy mode.

| Key | Action |
|-----|--------|
| `m` | Start move — right panel opens where the last copy or move went, else at current directory |
| `h/l/j/k` | Navigate destination panel to the target folder |
| `Enter` | Confirm move into the folder shown in the destination panel |
| `Esc` | Cancel move |

### Viewer panel

| Key | Action |
|-----|--------|
| `v` | Toggle the viewer panel |
| `Tab` | Switch focus between the file list and the viewer |
| `j` / `↓` | Scroll down |
| `k` / `↑` | Scroll up |
| `PgUp` / `PgDn` | Page up / down |
| `f` | Toggle fullscreen — the viewer takes the whole file area |
| `i` | Toggle the file info header — default application, size, dates |
| `/` | Search the viewed text — `Enter` runs the query, `Esc` cancels it |
| `n` / `Shift+N` | Go to the next / previous match |
| `Esc` / `Enter` / `q` / `v` | Close the viewer |

`Esc` also closes the viewer while the file list holds the focus (except in the
pinned panel, where `Esc` closes that panel first).

`/` searches what the viewer draws, not the raw bytes, so a match in a Markdown,
hex or archive listing lands on the row it is actually shown on. Matching is
literal and case-insensitive. The panel gives up its bottom row to the query and
a `3/12` match counter, every match on screen is marked, and the current one is
highlighted; `n` and `Shift+N` wrap around the ends. The search belongs to the
file being viewed — moving the file list to another file drops it.

`f` only works while the viewer holds the focus. A fullscreen viewer hides the
file list, so `Tab` — which hands the keys back to it — drops the viewer back to
its half of the screen.

`i` pins a header over the viewed file with what the OS knows about it — the
application that opens it, its size, and its modified / created / accessed
dates. It stays on as the viewer follows the file list, until `i` turns it off.
Binary files and files too large to view always show it.

While the viewer is open it follows the file-list cursor. Text files render through
[tui-view](https://github.com/gintsgints/tui-view), images render inline with
`ratatui-image`, and anything binary falls back to a hex view, headed by what the
OS knows about the file — the application that opens it, its size, and its
modified / created / accessed dates. Source files are
syntax-highlighted by their own Tree-sitter grammar — Rust, Python, JavaScript,
TypeScript (with JSX/TSX), Go, C, Bash, TOML, YAML, HTML, and CSS — while
Markdown and JSON keep their dedicated views. ZIP archives (`.zip`, `.jar`,
`.whl`, and friends) list their first level — the files and directories under
the archive root, each directory folded into one row with its item count and
size — read from the central directory alone, so nothing is decompressed.
Image decoding and
encoding happen off the UI thread, so browsing a directory of large images stays
responsive.

### Terminal panel

`t` opens a shell across the bottom of the window, started in the directory the
active panel is showing. The file panels above it get shorter — nothing is
covered up — and the shell keeps running while you browse.

| Key | Action |
|-----|--------|
| `t` | Open the shell panel, or give it the keys back when it is already open |
| `Ctrl+O` | Leave the shell, back to the file list — the shell keeps running |
| `Shift+T` | Close the shell panel and end the shell |

While the shell has the keys, every key goes to it — `q`, `Esc`, `Tab` and the
rest are the shell's, not lfm's. `Ctrl+O` is the one exception, and it is the way
back out. Exiting the shell itself (`exit`, `Ctrl+D`) closes the panel.

Whichever way the panel closes, both file panels are reloaded, so anything the
shell created or deleted shows up straight away.

The shell is `$SHELL` (`%COMSPEC%` on Windows), run on a real pty, so
full-screen programs — `vim`, `htop`, `less` — work inside the panel.

### Content search and file find

`s` greps file contents; `f` ranks file names. Both open the same overlay — a
query row on top, results below — and share one background index of the
directory, so switching between them costs nothing.

| Key | Action |
|-----|--------|
| `s` | Search file contents recursively in the current directory |
| `f` | Fuzzy-find files by name in the current directory |
| `Tab` / `Shift+Tab` | Move between the query row and the results list |
| `↓` (in query row) | Move to the results list |
| `←` / `→` | Move the cursor; running off the end of the query enters the mask field |
| `j` / `↓` | Move down in results |
| `k` / `↑` | Move up in results |
| `↑` (on first result) | Return to the query row |
| `Enter` | Navigate to the selected file |
| `Esc` | Close the overlay |

#### File mask

Beside the query sits a **mask** field limiting which files the query looks at.
It takes a comma-separated list of glob patterns, and matches when any one of
them does. An empty mask looks at everything.

| Pattern | Matches |
|---------|---------|
| `*.rs` | File name only, so every Rust file at any depth |
| `*.rs, *.toml` | Either — patterns are comma-separated |
| `src/**/*.rs` | Contains `/`, so it matches the path relative to the search root |
| `src/*.rs` | Only directly inside `src`; `*` does not cross a `/` |

A pattern that does not compile yet is skipped rather than rejected, so the
results do not blank out while you are still typing one.

### Other

| Key | Action |
|-----|--------|
| `?` | Show keybinding help |
| `q` | Quit and cd to active directory |

### Mouse

Dragging with the left button selects text inside the panel the drag started
in — it never spills into the panel beside it. On release the text is copied to
the system clipboard over OSC 52 (supported by iTerm2, kitty, WezTerm, Ghostty,
Alacritty, foot and others; in tmux set `set -g set-clipboard on`). Hold Shift
(Option in some macOS terminals) to use the terminal's own screen-wide
selection instead. The wheel scrolls like `↑` / `↓`.

## Preset commands

Press `x` in a file panel to open the **preset picker** — a list of user-defined commands loaded from `~/.config/lfm/commands.json`. On first run, lfm writes a starter file with a few examples.

### Picker keys

| Key | Action |
|-----|--------|
| `j` / `↓` | Move down |
| `k` / `↑` | Move up |
| `Enter` | Run the selected preset (prompts for `{input}` first if the template needs it) |
| *preset key* | Run the preset bound to that character straight away (see `key` below) |
| `Esc` | Close picker / back out of input step |

### Config format

Each entry in `commands.json` is a JSON object:

```json
{
  "presets": [
    { "label": "file (show type)",   "command": ["file", "{paths}"],          "output": "capture", "key": "f" },
    { "label": "wc (count lines)",   "command": ["wc", "-l", "{paths}"],      "output": "capture", "key": "w" },
    { "label": "grep for {input}",   "command": "grep -rn {input} {files}",   "output": "capture", "key": "g" },
    { "label": "open in VS Code",    "command": ["code", "{paths}"] }
  ]
}
```

- **`label`** — shown in the picker.
- **`command`** — an **array** runs the program directly (no shell, no quoting pitfalls); a **string** runs via `sh -c`, so pipes, redirects, and `&&` work.
- **`output`** *(optional)* — `background` (default), `block`, or `capture`. See below.
- **`key`** *(optional)* — a single character that runs this preset from the picker without selecting it first. Shown in a `[k]` column next to the label. Matching is case sensitive, so `"r"` and `"R"` are different bindings. A key bound here wins over the picker's own `j`/`k` navigation — the arrow keys always move regardless. If two presets share a key, the first one in the list runs.

### Placeholders

Templates may reference any of the following. Both `{files}` and `{paths}` expand to **N entries** (one per selected file) when used as a whole argv element; embedding them inside a larger string (e.g. `--out={files}.bak`) requires a single selection.

| Placeholder | Expands to |
|-------------|------------|
| `{files}` | File names as shown in the panel (relative to the panel's cwd) |
| `{paths}` | Absolute paths |
| `{cwd}` | The active panel's current directory (absolute) |
| `{input}` | A single value the picker prompts for (only when this placeholder is present) |

In `sh -c` mode every expanded value is single-quoted, so filenames with spaces or quotes stay safe.

### Selection model

Commands act on **marked files if any, otherwise the file under the cursor** — the same rule as copy, move, and delete. A command that references `{files}` or `{paths}` but has nothing selected (e.g. in an empty directory) raises an error and doesn't run.

The command's working directory is the active panel's current directory; both panels are refreshed when the command finishes.

### Output modes

| Mode | Behaviour |
|------|-----------|
| `background` *(default)* | Spawn and forget. Output is discarded. Good for GUI launches (`code`, `mpv`, `xdg-open`). |
| `block` | Suspend the TUI, run the command attached to the terminal, then wait for `Enter` to return. Good for interactive tools (`git log`, `htop`, anything piped to `less`). |
| `capture` | Run hidden, collect `stdout` + `stderr`, show the merged buffer in a scrollable popup with `exit N` in the header. Good for quick info commands (`file`, `wc`, `grep`). |

In the capture popup: `j`/`k` scroll a line, `PgUp`/`PgDn` page, `Esc` or `Enter` close.

## Session persistence

On quit, lfm saves the pinned directory list and the last copy/move destination to `~/.config/lfm/state.json`.

## Development

```bash
cargo build          # compile
cargo run            # compile and run
cargo test           # run tests
cargo fmt            # format code
cargo clippy -- -D warnings -W clippy::pedantic   # lint (hard mode)
```

### Debugging

An in-app debug log is available behind the `debug` cargo feature (off by default):

```bash
cargo run --features debug
```

With the feature enabled, press `` ` `` (backtick) to toggle a debug panel at the bottom of the screen. It shows the most recent internal log messages, including:

- The `Message` dispatched for each keypress
- Directory reads
- Content search timings — each search logs a summary line on completion, e.g. `grep "/path/to/dir" for "foo": 12 hit(s) in 4 file(s) of 340, 18.421ms`

Emit your own log lines from anywhere in the code with the `debug_log!` macro:

```rust
debug_log!("value = {value:?}");
```

Built with [ratatui](https://github.com/ratatui/ratatui).

## Architecture

lfm follows an **Elm-style MVU** (Model-View-Update) pattern. All state lives in an immutable `Model`; user input produces `Message` values; `update` is a pure function that returns a new `Model` plus an optional `Effect`; side effects (I/O, spawning threads) are executed in `main`.

### Data flow

```
keyboard event
      │
      ▼
 to_message()          ← input mode intercept (Filter / NewPath / Copy / …)
      │ Message
      ▼
   update()            ← pure; returns (Model, Effect)
      │
  ┌───┴──────────────────────────────────┐
  │ Model                                │ Effect
  ▼                                      ▼
view()                          spawn thread / open editor /
(ratatui render)                write state / quit
```

Background file transfers run in a dedicated OS thread and send `ProgressMsg` values over an `mpsc` channel. The main loop drains this channel each iteration and fires `Message::ProgressTick` / `Message::ProgressDone` into `update` so the progress bar stays live without blocking input.

Search works the same way, on top of one shared index. A background thread indexes the directory — pre-warmed once the cursor settles, so the first keystroke queries a ready index — and answers each query with an `EngineMsg::Content` or `EngineMsg::Files` batch. Every batch carries the `generation` of the query that produced it, so a batch for a query the user has already typed past is dropped rather than drawn. The content search and the file find share that one index, which is why switching between them costs nothing.

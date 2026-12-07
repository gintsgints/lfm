use ratatui::{crossterm::event::KeyEvent, layout::Position};

/// Which of the two search popups a message is for. They share a layout, a
/// key map and a handler; only the kind of result they collect differs.
#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SearchKind {
    /// Grep the indexed files for the query as literal text.
    Content,
    /// Rank the indexed file names against the query.
    Files,
}

/// A scrollable or selectable surface. Says where a `Nav` lands. The two file
/// panels and the pinned panel share one variant, since whichever has the
/// focus already picks between them.
#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// Whichever file panel — or the pinned panel — holds the focus.
    Panel,
    Help,
    Search(SearchKind),
    CommandPicker,
    Capture,
    FileView,
    /// The shell panel at the bottom of the screen.
    Terminal,
}

/// A move within a surface, independent of which surface receives it. A
/// surface that cannot page, or has nothing to mark, ignores those ops.
#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NavOp {
    Up,
    Down,
    PageUp,
    PageDown,
    /// Up that also toggles the entry it leaves, to mark a run of files.
    MarkUp,
    /// Down that also toggles the entry it leaves.
    MarkDown,
}

/// A text field somewhere in the UI. Every one of them is an
/// `input_box::Model`, so they all answer the same `EditOp`s; the field only
/// says which one the edit lands in.
#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// The filter bar above a file panel.
    Filter,
    /// The "create file or directory" dialog.
    NewPath,
    /// The "jump to path" dialog.
    GotoPath,
    /// The rename dialog, shared by rename-in-place and copy/move-with-rename.
    Rename,
    /// The `{input}` step of a preset command.
    CommandInput,
    /// A search popup's query row, which holds both the query and the file
    /// mask; the panel tracks which of the two has the cursor.
    SearchQuery(SearchKind),
    /// The `/` query row at the bottom of the viewer panel.
    ViewSearch,
}

/// One editing keystroke, independent of which field receives it.
#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EditOp {
    Char(char),
    Backspace,
    CursorLeft,
    CursorRight,
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Copy)]
pub enum Message {
    /// One editing keystroke in one text field. `keys.rs` picks the field from
    /// the current input mode, so every field shares this single variant.
    Edit(Field, EditOp),
    /// One move within one surface. `keys.rs` picks the surface from the
    /// current input mode, so every list and viewer shares this variant.
    Nav(Surface, NavOp),
    /// Put a text field on screen with the keys.
    Open(Field),
    /// Dismiss a text field without acting on what was typed.
    Cancel(Field),
    /// Dismiss an overlay. Opening one is not the mirror of this — each of
    /// `SearchOpen`, `OpenCommandPicker` and `ViewFile` does real work first —
    /// but every one of them is dismissed the same way.
    Close(Surface),
    Quit,
    NextPanel,
    PrevPanel,
    DirUp,
    DirEnter,
    ClearSelection,
    TogglePinnedPanel,
    PinCurrentDir,
    SelectPinnedDir,
    DeletePinnedDir,
    /// Enter in the filter bar: close the filter and show the whole list
    /// again, keeping the cursor on the entry it picked.
    AcceptFilter,
    FilterBarDown,
    NewPathConfirm,
    DeleteFiles,
    DeleteConfirm,
    DeleteCancel,
    StartCopy,
    ConfirmCopy,
    CancelCopy,
    StartMove,
    ConfirmMove,
    CancelMove,
    StartCopyRename,
    StartMoveRename,
    RenameInPlace,
    ConfirmRename,
    ToggleHelp,
    OpenEditor,
    OpenDefault,
    CycleSort,
    ZipFiles,
    UnzipFile,
    GotoPathConfirm,
    ProgressTick {
        current: u64,
        total: u64,
    },
    ProgressDone,
    OverwriteConfirm,
    OverwriteCancel,
    DismissError,
    /// Open a search popup over the active panel's directory.
    SearchOpen(SearchKind),
    /// Hand the keys between a search popup's query row and its results.
    SearchToggleFocus(SearchKind),
    SearchConfirm(SearchKind),
    /// Shift was pressed (`true`) or released (`false`); updates the hint bar.
    SetShiftHeld(bool),
    OpenCommandPicker,
    CommandPickerConfirm,
    /// A character typed in the preset picker: runs the preset bound to it, or
    /// falls back to the picker's `j`/`k` navigation when nothing is bound.
    CommandPickerShortcut(char),
    CommandInputConfirm,
    ViewFile,
    /// Grow the open viewer panel to the whole file area, or shrink it back to
    /// its half. Only reaches `update` while the viewer holds the focus.
    ToggleFileViewFullscreen,
    /// Show or hide the file-info header — default application, size, dates —
    /// over the viewed file. Only reaches `update` while the viewer holds the
    /// focus.
    ToggleFileInfo,
    /// Run what was typed in the viewer's `/` row, and go to the first match at
    /// or after where the viewer is scrolled to.
    ViewSearchConfirm,
    /// Go to the next match of the viewer's standing query, wrapping at the end.
    ViewSearchNext,
    /// Go to the previous match, wrapping at the start.
    ViewSearchPrev,
    /// Open the shell panel over the active panel's directory, or — when one is
    /// already open — hand it the keys.
    OpenTerminal,
    /// Hand the keys back from the shell panel to the file list, leaving the
    /// shell running.
    UnfocusTerminal,
    /// A keystroke destined for the open shell rather than for lfm.
    TerminalKey(KeyEvent),
    /// The left mouse button went down: start selecting in the panel under it.
    MousePress(Position),
    /// The pointer moved with the left button held.
    MouseDrag(Position),
    /// The left button came up: the selection is copied.
    MouseRelease(Position),
    #[cfg(feature = "debug")]
    ToggleDebug,
}

impl Message {
    /// Whether handling this message writes to the filesystem, which makes a
    /// built search index stale. Copies, moves, deletes and renames run in the
    /// background instead and are noticed when their progress finishes.
    pub fn mutates_filesystem(self) -> bool {
        matches!(
            self,
            // What a shell keystroke does is unknowable from here, so every one
            // of them counts as a write.
            Self::NewPathConfirm | Self::ZipFiles | Self::UnzipFile | Self::TerminalKey(_)
        )
    }
}

use std::{
    io,
    path::{Path, PathBuf},
};

use crate::file_find::FileFindResult;
use crate::presets::Preset;
use crate::search::SearchResult;
use crate::state::PersistedState;
use crate::ui::{file_panel, input_box, pinned_panel};
use ratatui_image::picker::Picker;
use tui_view::{ViewRegistry, ViewState};

use crate::image_view::ImageView;
use crate::mouse_select::MouseSelect;
use crate::terminal::TerminalPanel;
use crate::view_search::ViewSearch;

/// State of a query popup backed by a background search engine: the content
/// search (`ContentSearch`) and the file find (`FileFind`) differ only in what
/// a result is.
pub struct ResultPanel<T> {
    pub root: PathBuf,
    pub query: input_box::Model,
    /// Glob patterns restricting which files the query looks at, edited in the
    /// field to the right of the query.
    pub mask: input_box::Model,
    pub results: Vec<T>,
    pub selection: usize,
    /// First result row shown, kept between frames so moving the selection
    /// back up scrolls only once it reaches the top edge.
    pub scroll_offset: usize,
    pub done: bool,
    /// The index for `root` is still being built; a query typed now runs as
    /// soon as it is ready.
    pub indexing: bool,
    pub input_focused: bool,
    /// Which of the two input fields the input row is on. Tab returns to
    /// whichever it names.
    pub input_field: InputField,
}

/// The two fields of a result panel's input row.
#[derive(Clone, Copy, PartialEq)]
pub enum InputField {
    Query,
    /// The glob patterns limiting which files the query looks at.
    Mask,
}

impl<T> ResultPanel<T> {
    pub fn new(root: PathBuf) -> Self {
        let mut query = input_box::Model::new();
        query.open();
        let mut mask = input_box::Model::new();
        mask.open();
        Self {
            root,
            query,
            mask,
            results: Vec::new(),
            selection: 0,
            scroll_offset: 0,
            done: true,
            indexing: false,
            input_focused: true,
            input_field: InputField::Query,
        }
    }
}

/// A search result the file list can be moved onto. Both kinds of result carry
/// the path they were found at; that is all confirming one needs.
pub trait Located {
    fn path(&self) -> &Path;
}

impl Located for SearchResult {
    fn path(&self) -> &Path {
        &self.path
    }
}

impl Located for FileFindResult {
    fn path(&self) -> &Path {
        &self.path
    }
}

pub type ContentSearch = ResultPanel<SearchResult>;
pub type FileFind = ResultPanel<FileFindResult>;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TransferOp {
    Copy,
    Move,
    Delete,
}

pub struct TransferProgress {
    pub op: TransferOp,
    pub current: u64,
    pub total: u64,
}

/// A copy or move that has been confirmed but not yet started, described by the
/// exact sources and destination so it can be launched as-is once any overwrite
/// prompt is resolved.
pub enum PendingKind {
    Copy(Vec<PathBuf>, PathBuf),
    Move(Vec<PathBuf>, PathBuf),
    CopyRename(PathBuf, PathBuf),
    MoveRename(PathBuf, PathBuf),
}

impl PendingKind {
    pub fn op(&self) -> TransferOp {
        match self {
            PendingKind::Copy(..) | PendingKind::CopyRename(..) => TransferOp::Copy,
            PendingKind::Move(..) | PendingKind::MoveRename(..) => TransferOp::Move,
        }
    }

    /// Whether the transfer would land every source back where it already is —
    /// copying or moving into the folder the entry lives in, under its own
    /// name. Nothing to do, so it is reported instead of run.
    pub fn is_same_location(&self) -> bool {
        match self {
            PendingKind::Copy(sources, dst_dir) | PendingKind::Move(sources, dst_dir) => {
                !sources.is_empty()
                    && sources
                        .iter()
                        .all(|src| src.parent().is_some_and(|parent| parent == dst_dir))
            }
            PendingKind::CopyRename(src, dst) | PendingKind::MoveRename(src, dst) => src == dst,
        }
    }

    /// Names of destination entries that already exist and would be overwritten.
    /// A source whose destination path is itself (copy/move onto the same
    /// location) is not reported as a conflict.
    pub fn conflicts(&self) -> Vec<String> {
        match self {
            PendingKind::Copy(sources, dst_dir) | PendingKind::Move(sources, dst_dir) => sources
                .iter()
                .filter_map(|src| {
                    let name = src.file_name()?;
                    let target = dst_dir.join(name);
                    (target != *src && target.exists()).then(|| name.to_string_lossy().into_owned())
                })
                .collect(),
            PendingKind::CopyRename(src, dst) | PendingKind::MoveRename(src, dst) => {
                if dst != src && dst.exists() {
                    vec![
                        dst.file_name()
                            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
                    ]
                } else {
                    Vec::new()
                }
            }
        }
    }
}

/// A transfer awaiting the user's answer to an overwrite prompt.
pub struct PendingOverwrite {
    pub kind: PendingKind,
    pub conflicts: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum TransferMode {
    #[default]
    None,
    Copy,
    CopyRename,
    Move,
    MoveRename,
    Rename,
}

impl TransferMode {
    pub fn is_copy(self) -> bool {
        matches!(self, Self::Copy | Self::CopyRename)
    }

    pub fn is_move(self) -> bool {
        matches!(self, Self::Move | Self::MoveRename)
    }

    pub fn with_rename(self) -> bool {
        matches!(self, Self::CopyRename | Self::MoveRename)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum ActivePanel {
    LeftFiles,
    RightFiles,
    Pinned,
}

impl ActivePanel {
    pub fn next(self) -> Self {
        match self {
            ActivePanel::LeftFiles => ActivePanel::RightFiles,
            ActivePanel::RightFiles => ActivePanel::LeftFiles,
            ActivePanel::Pinned => ActivePanel::Pinned,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            ActivePanel::LeftFiles => ActivePanel::RightFiles,
            ActivePanel::RightFiles => ActivePanel::LeftFiles,
            ActivePanel::Pinned => ActivePanel::Pinned,
        }
    }
}

/// Open command picker. While `input` is `Some`, the picker has moved on to
/// the second step (collecting `{input}`) for the highlighted preset.
pub struct CommandPicker {
    pub presets: Vec<Preset>,
    pub selection: usize,
    pub input: Option<input_box::Model>,
}

impl CommandPicker {
    pub fn new(presets: Vec<Preset>) -> Self {
        Self {
            presets,
            selection: 0,
            input: None,
        }
    }

    /// Index of the first preset whose configured shortcut is `c`. Matching is
    /// case sensitive, so `r` and `R` can be bound to different presets.
    pub fn shortcut_index(&self, c: char) -> Option<usize> {
        self.presets.iter().position(|p| p.key == Some(c))
    }

    /// Whether any preset has a shortcut, so the picker knows to show the key
    /// column and its hint.
    pub fn has_shortcuts(&self) -> bool {
        self.presets.iter().any(|p| p.key.is_some())
    }
}

/// What the viewer panel is showing: either text rendered by `tui-view`, or a
/// decoded image handed to the terminal's graphics protocol.
///
/// For text, rendering, scroll position and the width cache live in the
/// `tui-view` [`ViewState`], which picks a per-format view (Markdown, JSON,
/// plain text) for the file. For an image, the [`ImageView`] owns a worker
/// thread that decodes the file and re-encodes it whenever the panel's size
/// changes, so neither ever runs during a render.
// The text state outweighs the boxed image, but only one viewer is ever open,
// so the spare bytes in the image variant cost nothing worth a box.
#[allow(clippy::large_enum_variant)]
pub enum ViewContent {
    Text(ViewState),
    /// Boxed because a decoded image protocol dwarfs the text state.
    Image(Box<ImageView>),
}

impl ViewContent {
    /// Label for the panel title, standing in for the format view's name.
    pub fn kind_name(&self) -> &str {
        match self {
            Self::Text(state) => state.view().name(),
            Self::Image(_) => "Image",
        }
    }
}

/// Where the keys go while the viewer panel is open, and how much of the file
/// area it takes. One value rather than two flags because fullscreen implies
/// the viewer has the keys: the file list it hides must never be the one
/// answering them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewerFocus {
    /// Keys go to the file list; the viewer shows the highlighted file on the
    /// right half.
    FileList,
    /// Keys go to the viewer, which still sits on the right half.
    Viewer,
    /// Keys go to the viewer, which takes the whole file area.
    Fullscreen,
}

impl ViewerFocus {
    /// Whether the viewer — rather than the file list — has the keys.
    pub fn has_keys(self) -> bool {
        matches!(self, Self::Viewer | Self::Fullscreen)
    }

    pub fn is_fullscreen(self) -> bool {
        matches!(self, Self::Fullscreen)
    }
}

/// Contents of a file, displayed in the viewer panel on the right.
///
/// `path` is the entry the contents were read from; it is what tells the viewer
/// that the file panel has moved on to another file.
pub struct FileView {
    pub name: String,
    pub path: PathBuf,
    pub content: ViewContent,
    /// The `/` text search over the rendered contents.
    pub search: ViewSearch,
    /// Body size of the last render. Both are 0 until the panel has been drawn
    /// once; the search needs the width to place its matches, and the height to
    /// tell whether one is already on screen.
    pub viewport_width: u16,
    pub viewport_height: u16,
    /// The text says why the entry cannot be shown — a directory, a file too
    /// large — rather than being its contents.
    pub shows_reason: bool,
}

impl FileView {
    pub fn new(name: String, path: PathBuf, content: ViewContent) -> Self {
        Self {
            name,
            path,
            content,
            search: ViewSearch::new(),
            viewport_width: 0,
            viewport_height: 0,
            shows_reason: false,
        }
    }
}

/// Output of a `capture`-mode preset, displayed on its own full screen.
pub struct CaptureView {
    pub label: String,
    /// `None` means the command failed to spawn (binary not found, etc.).
    pub exit_code: Option<i32>,
    pub output: String,
    pub scroll: u16,
    /// Body size of the last render, used to clamp `scroll` to the wrapped
    /// output. Both are 0 until the view has been drawn once.
    pub viewport_width: u16,
    pub viewport_height: u16,
}

pub struct Model {
    pub active_panel: ActivePanel,
    /// The file panel that was active when the pinned panel was opened.
    pub origin_panel: ActivePanel,
    pub left_files: file_panel::Model,
    pub right_files: file_panel::Model,
    pub pinned_panel: pinned_panel::Model,
    pub transfer_mode: TransferMode,
    /// Folder the last copy or move went to. The destination panel opens
    /// here next time, since transfers tend to go to the same place.
    pub last_transfer_dir: Option<PathBuf>,
    pub rename_input: input_box::Model,
    pub show_help: bool,
    /// Index of the highlighted line in the help panel; drives its scrolling.
    pub help_selection: usize,
    /// Whether Shift is currently held. Tracked only when the terminal reports
    /// key release events (Kitty protocol), so the bottom hint bar can show the
    /// shifted command set while Shift is down. Stays `false` otherwise.
    pub shift_held: bool,
    #[cfg(feature = "debug")]
    pub show_debug: bool,
    pub progress: Option<TransferProgress>,
    /// A confirmed copy/move held back while the user answers an overwrite prompt.
    pub pending_overwrite: Option<PendingOverwrite>,
    /// Name to select in the left panel after the next `progress_done`.
    pub pending_select: Option<String>,
    pub error_message: Option<String>,
    pub content_search: Option<ContentSearch>,
    pub file_find: Option<FileFind>,
    pub command_picker: Option<CommandPicker>,
    pub capture_view: Option<CaptureView>,
    pub file_view: Option<FileView>,
    /// Who has the keys while the viewer is up, and how big it is. Only
    /// meaningful while `file_view` is open; Tab moves the keys, `f` the size.
    pub file_view_focus: ViewerFocus,
    /// `i` in the viewer: head every viewed file with its info — default
    /// application, size, dates — not only the hex view's binaries.
    pub show_file_info: bool,
    /// Per-format views the file viewer picks from, by file extension.
    pub view_registry: ViewRegistry,
    /// Terminal graphics capabilities and font size, queried once at startup.
    /// `None` until then — and in tests, where there is no terminal to query —
    /// which makes the viewer fall back to its text path for image files.
    pub picker: Option<Picker>,
    /// The shell panel at the bottom of the screen, while one is open. It
    /// tracks its own focus, since that only means anything while it is up.
    pub terminal: Option<TerminalPanel>,
    /// Where panels sit on screen and the mouse selection being made in one.
    pub mouse: MouseSelect,
}

impl Model {
    /// Directory the user is browsing right now — the root a search would use.
    /// The pinned panel has no directory of its own, so it reports the left
    /// panel's, matching where a search opened from it would run.
    pub fn active_dir(&self) -> &std::path::Path {
        match self.active_panel {
            ActivePanel::RightFiles => &self.right_files.current_dir,
            ActivePanel::LeftFiles | ActivePanel::Pinned => &self.left_files.current_dir,
        }
    }

    pub fn init(persisted: PersistedState) -> io::Result<Self> {
        let cwd = std::env::current_dir()?;
        Ok(Self {
            active_panel: ActivePanel::LeftFiles,
            origin_panel: ActivePanel::LeftFiles,
            left_files: file_panel::Model::init(cwd.clone())?,
            right_files: file_panel::Model::init(cwd)?,
            pinned_panel: pinned_panel::Model::with_pins(persisted.pins),
            transfer_mode: TransferMode::None,
            last_transfer_dir: persisted.last_transfer_dir,
            rename_input: input_box::Model::new(),
            show_help: false,
            help_selection: 0,
            shift_held: false,
            #[cfg(feature = "debug")]
            show_debug: true,
            progress: None,
            pending_overwrite: None,
            pending_select: None,
            error_message: None,
            content_search: None,
            file_find: None,
            command_picker: None,
            capture_view: None,
            file_view: None,
            file_view_focus: ViewerFocus::FileList,
            show_file_info: false,
            view_registry: ViewRegistry::with_defaults(),
            picker: None,
            terminal: None,
            mouse: MouseSelect::default(),
        })
    }

    pub fn to_persisted(&self) -> PersistedState {
        PersistedState {
            pins: self.pinned_panel.pins.clone(),
            last_transfer_dir: self.last_transfer_dir.clone(),
        }
    }
}

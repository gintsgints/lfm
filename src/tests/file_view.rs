use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui_image::picker::Picker;
use tui_view::ViewRegistry;

use crate::image_view::{self, ImageView};
use crate::keys::{input_mode, to_message};
use crate::message::{Message, NavOp, SearchKind, Surface};
use crate::model::{Model, ViewContent, ViewerFocus};
use crate::state::PersistedState;
use crate::ui::file_panel;
use crate::update::update;

/// The name of the view the open viewer picked.
fn view_name(model: &Model) -> &str {
    model.file_view.as_ref().unwrap().content.kind_name()
}

/// The message `code` produces for `model`'s current input mode.
fn key_message(model: &Model, code: KeyCode) -> Option<Message> {
    let event = Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
    to_message(&event, model.active_panel, &input_mode(model))
}

/// A model whose left panel shows `name` with `contents`, cursor on it.
fn model_with_file(name: &str, contents: &[u8]) -> Model {
    let dir = temp_dir();
    fs::write(dir.join(name), contents).unwrap();
    let mut model = Model::init(PersistedState::default()).unwrap();
    model.left_files = file_panel::Model::init(dir).unwrap();
    model.left_files.selection = 0;
    model
}

/// A binary file opens in the hex view rather than reporting that it is not
/// text, whatever its extension says.
#[test]
fn binary_file_opens_in_the_hex_view() {
    let model = model_with_file("data.json", &[0x00, 0x01, 0xff, 0xfe]);
    let (model, _) = update(model, Message::ViewFile);
    assert_eq!(view_name(&model), "Hex");
}

/// The hex view heads its dump with what the OS knows about the file: the
/// application that opens it, its size and its dates.
#[test]
fn binary_file_shows_its_file_info() {
    let model = model_with_file("data.bin", &[0x00, 0x01, 0xff, 0xfe]);
    let (mut model, _) = update(model, Message::ViewFile);
    let ViewContent::Text(state) = &model.file_view.as_ref().unwrap().content else {
        panic!("expected a text view");
    };
    assert_eq!(state.file_info().map(tui_view::FileInfo::size), Some(4));

    let dump = draw_dump(&mut model, 120, 24);
    assert!(dump.contains("Opens with"), "{dump}");
    assert!(dump.contains("4 bytes"), "{dump}");
    assert!(dump.contains("Modified"), "{dump}");
}

/// Draw the model once and return what reached the screen.
fn draw_dump(model: &mut Model, width: u16, height: u16) -> String {
    let backend = ratatui::backend::TestBackend::new(width, height);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| crate::view::view(model, f)).unwrap();
    format!("{:?}", terminal.backend().buffer())
}

/// A text file with an unknown extension still gets the plain-text view.
#[test]
fn text_file_with_unknown_extension_opens_as_plain_text() {
    let model = model_with_file("Makefile", b"all:\n\techo hi\n");
    let (model, _) = update(model, Message::ViewFile);
    assert_eq!(view_name(&model), "Plain text");
}

/// Text in a legacy single-byte encoding is still text: a Windows-1257 `.txt`
/// is not valid UTF-8, and must not be sniffed into the hex view for it.
#[test]
fn non_utf8_text_file_opens_as_plain_text() {
    let model = model_with_file("notes.txt", b"Latvie\xf0u valoda\r\n");
    let (model, _) = update(model, Message::ViewFile);
    assert_eq!(view_name(&model), "Plain text");
}

/// A `.cmd` script — an extension no view claims — falls back to plain text,
/// whatever code page it was written in.
#[test]
fn non_utf8_cmd_script_opens_as_plain_text() {
    let model = model_with_file("build.cmd", b"@echo off\r\nREM \xe8\xe9\r\n");
    let (model, _) = update(model, Message::ViewFile);
    assert_eq!(view_name(&model), "Plain text");
}

/// UTF-16 is text too. Its NUL bytes would otherwise read as binary, so the
/// viewer re-encodes it before deciding.
#[test]
fn utf16_text_file_opens_as_plain_text() {
    let mut bytes = vec![0xff, 0xfe];
    bytes.extend("hi\r\n".encode_utf16().flat_map(u16::to_le_bytes));
    let model = model_with_file("wide.txt", &bytes);
    let (model, _) = update(model, Message::ViewFile);
    assert_eq!(view_name(&model), "Plain text");
    let ViewContent::Text(state) = &model.file_view.as_ref().unwrap().content else {
        panic!("expected a text view");
    };
    assert_eq!(state.bytes(), b"hi\r\n");
}

/// A byte-order mark is not content: dropping it keeps a stray glyph off the
/// first line.
#[test]
fn utf8_bom_is_stripped() {
    let model = model_with_file("bom.txt", b"\xef\xbb\xbfhello\n");
    let (model, _) = update(model, Message::ViewFile);
    let ViewContent::Text(state) = &model.file_view.as_ref().unwrap().content else {
        panic!("expected a text view");
    };
    assert_eq!(state.bytes(), b"hello\n");
}

/// Extension still decides among text formats.
#[test]
fn markdown_file_opens_in_the_markdown_view() {
    let model = model_with_file("notes.md", b"# Title\n");
    let (model, _) = update(model, Message::ViewFile);
    assert_eq!(view_name(&model), "Markdown");
}

/// Source files go to the Tree-sitter view for their language, so they render
/// highlighted instead of as plain text.
#[test]
fn source_file_opens_in_the_tree_sitter_view() {
    let model = model_with_file("main.rs", b"fn main() {}\n");
    let (model, _) = update(model, Message::ViewFile);
    assert_eq!(view_name(&model), "Rust");
}

/// A ZIP archive lists its entries instead of falling back to the hex view,
/// even though its bytes are binary.
#[test]
fn zip_archive_opens_in_the_zip_view() {
    let dir = temp_dir();
    let inner = dir.join("payload.txt");
    fs::write(&inner, b"alpha").unwrap();
    let archive = dir.join("bundle.zip");
    crate::archive::zip_paths(&[inner], &archive).unwrap();

    let mut model = Model::init(PersistedState::default()).unwrap();
    model.left_files = file_panel::Model::init(dir).unwrap();
    model.left_files.selection = 0;

    let (model, _) = update(model, Message::ViewFile);
    assert_eq!(model.file_view.as_ref().unwrap().name, "bundle.zip");
    assert_eq!(view_name(&model), "Zip");
}

/// An archive past the viewer's size limit lists all the same: the limit keeps
/// unreadable bulk out of the viewer, and an archive listing is neither.
#[test]
fn oversized_zip_archive_still_lists() {
    let dir = temp_dir();
    let inner = dir.join("payload.bin");
    fs::write(&inner, incompressible(6 * 1024 * 1024)).unwrap();
    let archive = dir.join("archive.zip");
    crate::archive::zip_paths(&[inner], &archive).unwrap();
    assert!(fs::metadata(&archive).unwrap().len() > 5 * 1024 * 1024);

    let mut model = Model::init(PersistedState::default()).unwrap();
    model.left_files = file_panel::Model::init(dir).unwrap();
    model.left_files.selection = 0;

    let (model, _) = update(model, Message::ViewFile);
    assert_eq!(model.file_view.as_ref().unwrap().name, "archive.zip");
    assert_eq!(view_name(&model), "Zip");
}

/// `len` bytes that deflate cannot shrink, so an archive of them stays large.
fn incompressible(len: usize) -> Vec<u8> {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            // Bits 24..32, the same byte `(state >> 24) as u8` would keep.
            state.to_le_bytes()[3]
        })
        .collect()
}

/// The registry picks a per-format view by extension.
#[test]
fn registry_picks_view_by_extension() {
    let registry = ViewRegistry::with_defaults();
    assert_eq!(
        registry.find(Path::new("README.md")).map(|v| v.name()),
        Some("Markdown")
    );
    assert_eq!(
        registry.find(Path::new("data.json")).map(|v| v.name()),
        Some("JSON")
    );
    assert_eq!(
        registry.find(Path::new("lib.rs")).map(|v| v.name()),
        Some("Rust")
    );
    assert_eq!(
        registry.find(Path::new("setup.py")).map(|v| v.name()),
        Some("Python")
    );
}

/// An unknown extension matches no view; the viewer falls back to plain text.
#[test]
fn registry_has_no_view_for_unknown_extension() {
    let registry = ViewRegistry::with_defaults();
    assert!(registry.find(Path::new("Makefile")).is_none());
}

fn temp_dir() -> PathBuf {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("lfm-view-{}-{}", std::process::id(), n));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A model whose left panel shows `a.txt` and `b.txt`, cursor on the first.
fn model_with_two_files() -> Model {
    let dir = temp_dir();
    fs::write(dir.join("a.txt"), b"alpha").unwrap();
    fs::write(dir.join("b.txt"), b"beta").unwrap();
    let mut model = Model::init(PersistedState::default()).unwrap();
    model.left_files = file_panel::Model::init(dir).unwrap();
    model.left_files.selection = 0;
    model
}

/// `v` opens the viewer panel on the highlighted file, and `v` again closes it.
#[test]
fn view_key_toggles_the_panel() {
    let model = model_with_two_files();
    let (model, _) = update(model, Message::ViewFile);
    let view = model.file_view.as_ref().expect("viewer should be open");
    assert_eq!(view.name, "a.txt");
    assert!(
        !model.file_view_focus.has_keys(),
        "focus stays on the file list when the viewer opens"
    );

    let (model, _) = update(model, Message::ViewFile);
    assert!(model.file_view.is_none(), "second `v` closes the viewer");
}

/// Tab moves the focus between the file list and the open viewer instead of
/// switching file panels.
#[test]
fn tab_moves_focus_between_file_list_and_viewer() {
    let model = model_with_two_files();
    let (model, _) = update(model, Message::ViewFile);

    let (model, _) = update(model, Message::NextPanel);
    assert!(model.file_view_focus.has_keys());

    let (model, _) = update(model, Message::NextPanel);
    assert!(!model.file_view_focus.has_keys());
}

/// Moving the cursor in the file list reloads the viewer for the new file.
#[test]
fn moving_in_the_file_list_updates_the_viewer() {
    let model = model_with_two_files();
    let (model, _) = update(model, Message::ViewFile);
    assert_eq!(model.file_view.as_ref().unwrap().name, "a.txt");

    let (model, _) = update(model, Message::Nav(Surface::Panel, NavOp::Down));
    assert_eq!(model.file_view.as_ref().unwrap().name, "b.txt");
}

/// A model whose left panel shows a 2x2 PNG, with a picker that renders it as
/// halfblocks — the one protocol that needs no terminal to query.
fn model_with_an_image() -> Model {
    let dir = temp_dir();
    image::RgbaImage::new(2, 2)
        .save(dir.join("pic.png"))
        .unwrap();
    let mut model = Model::init(PersistedState::default()).unwrap();
    model.left_files = file_panel::Model::init(dir).unwrap();
    model.left_files.selection = 0;
    model.picker = Some(Picker::halfblocks());
    model
}

/// Run the event loop's drain step until the image worker has answered, so the
/// test does not depend on how fast the thread gets there.
fn wait_for_decode(model: &mut Model) -> &ImageView {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        image_view::drain(model);
        let ViewContent::Image(view) = &model.file_view.as_ref().unwrap().content else {
            panic!("viewer should be showing an image");
        };
        if view.is_decoded() {
            break;
        }
        assert!(Instant::now() < deadline, "image worker never answered");
        std::thread::sleep(Duration::from_millis(5));
    }
    let ViewContent::Image(view) = &model.file_view.as_ref().unwrap().content else {
        unreachable!("checked above");
    };
    view
}

/// An image file opens in the image view rather than as text, and its worker
/// decodes it without the UI thread doing the work.
#[test]
fn image_file_opens_in_the_image_view() {
    let model = model_with_an_image();
    let (mut model, _) = update(model, Message::ViewFile);
    assert_eq!(
        model.file_view.as_ref().unwrap().content.kind_name(),
        "Image"
    );

    let view = wait_for_decode(&mut model);
    assert_eq!(view.error, None, "the 2x2 PNG should decode");
}

/// A file with an image extension that does not decode reports the failure in
/// the panel instead of leaving it blank.
#[test]
fn undecodable_image_reports_an_error() {
    let dir = temp_dir();
    fs::write(dir.join("broken.png"), b"not really a png").unwrap();
    let mut model = Model::init(PersistedState::default()).unwrap();
    model.left_files = file_panel::Model::init(dir).unwrap();
    model.left_files.selection = 0;
    model.picker = Some(Picker::halfblocks());

    let (mut model, _) = update(model, Message::ViewFile);
    let view = wait_for_decode(&mut model);
    assert!(view.error.is_some());
}

/// Without a picker — no terminal was queried, or it draws no graphics — an
/// image falls back to the hex view rather than an empty panel.
#[test]
fn image_file_without_a_picker_falls_back_to_hex() {
    let mut model = model_with_an_image();
    model.picker = None;
    let (model, _) = update(model, Message::ViewFile);
    let view = model.file_view.as_ref().expect("viewer should be open");
    assert!(matches!(view.content, ViewContent::Text(_)));
    assert_eq!(view.content.kind_name(), "Hex");
}

/// Scrolling keys are inert on an image: it is drawn to fit the panel.
#[test]
fn scrolling_an_image_leaves_it_open() {
    let model = model_with_an_image();
    let (model, _) = update(model, Message::ViewFile);
    let (model, _) = update(model, Message::Nav(Surface::FileView, NavOp::Down));
    let (model, _) = update(model, Message::Nav(Surface::FileView, NavOp::PageDown));
    let view = model
        .file_view
        .as_ref()
        .expect("viewer should still be open");
    assert!(matches!(view.content, ViewContent::Image(_)));
}

/// Esc closes the viewer while the file list still holds the focus, the same
/// way it cancels a pending copy from either panel.
#[test]
fn esc_from_the_file_list_closes_the_viewer() {
    let model = model_with_two_files();
    let (model, _) = update(model, Message::ViewFile);
    assert!(!model.file_view_focus.has_keys(), "viewer opens unfocused");

    let msg = key_message(&model, KeyCode::Esc).expect("Esc should close the viewer");
    assert!(matches!(msg, Message::Close(Surface::FileView)));

    let (model, _) = update(model, msg);
    assert!(model.file_view.is_none());
}

/// With the viewer open, keys other than Esc still reach the file list.
#[test]
fn other_keys_still_reach_the_file_list_with_the_viewer_open() {
    let model = model_with_two_files();
    let (model, _) = update(model, Message::ViewFile);
    let msg = key_message(&model, KeyCode::Char('j')).expect("j should move the cursor");
    assert!(matches!(msg, Message::Nav(Surface::Panel, NavOp::Down)));
}

/// `f` in the focused viewer grows it to the whole file area, and `f` again
/// puts it back on its half.
#[test]
fn f_toggles_fullscreen_in_the_focused_viewer() {
    let model = model_with_two_files();
    let (model, _) = update(model, Message::ViewFile);
    let (model, _) = update(model, Message::NextPanel);
    assert!(model.file_view_focus.has_keys());

    let msg = key_message(&model, KeyCode::Char('f')).expect("f should toggle fullscreen");
    assert!(matches!(msg, Message::ToggleFileViewFullscreen));
    let (model, _) = update(model, msg);
    assert_eq!(model.file_view_focus, ViewerFocus::Fullscreen);

    let (model, _) = update(model, Message::ToggleFileViewFullscreen);
    assert_eq!(model.file_view_focus, ViewerFocus::Viewer);
}

/// `i` in the focused viewer heads a text file with its info, keeps it on as the
/// viewer follows the file list, and `i` again takes it off.
#[test]
fn i_toggles_the_file_info_header() {
    let model = model_with_two_files();
    let (model, _) = update(model, Message::ViewFile);
    let (mut model, _) = update(model, Message::NextPanel);
    assert!(!draw_dump(&mut model, 120, 24).contains("Opens with"));

    let msg = key_message(&model, KeyCode::Char('i')).expect("i should toggle file info");
    assert!(matches!(msg, Message::ToggleFileInfo));
    let (mut model, _) = update(model, msg);
    let dump = draw_dump(&mut model, 120, 24);
    assert!(dump.contains("Opens with"), "{dump}");
    assert!(dump.contains("5 bytes"), "{dump}");
    assert!(dump.contains("alpha"), "{dump}");
    assert_eq!(view_name(&model), "Plain text");

    // Back on the file list, the next file still shows its info.
    let (model, _) = update(model, Message::NextPanel);
    let (mut model, _) = update(model, Message::Nav(Surface::Panel, NavOp::Down));
    let dump = draw_dump(&mut model, 120, 24);
    assert!(dump.contains("4 bytes"), "{dump}");

    let (model, _) = update(model, Message::NextPanel);
    let (mut model, _) = update(model, Message::ToggleFileInfo);
    assert!(!draw_dump(&mut model, 120, 24).contains("Opens with"));
}

/// A file too large to view shows its info in place of its contents.
#[test]
fn oversized_file_shows_its_file_info() {
    let model = model_with_file("big.log", &vec![b'x'; 6 * 1024 * 1024]);
    let (mut model, _) = update(model, Message::ViewFile);
    let dump = draw_dump(&mut model, 120, 24);
    assert!(dump.contains("file too large"), "{dump}");
    assert!(dump.contains("Opens with"), "{dump}");
}

/// With the file list focused, `f` still opens the fuzzy finder: the viewer
/// only claims the key while it holds the keys itself.
#[test]
fn f_still_finds_files_while_the_file_list_has_the_focus() {
    let model = model_with_two_files();
    let (model, _) = update(model, Message::ViewFile);
    assert!(!model.file_view_focus.has_keys());

    let msg = key_message(&model, KeyCode::Char('f')).expect("f should open the finder");
    assert!(matches!(msg, Message::SearchOpen(SearchKind::Files)));

    let (model, _) = update(model, Message::ToggleFileViewFullscreen);
    assert_eq!(
        model.file_view_focus,
        ViewerFocus::FileList,
        "fullscreen needs the viewer to hold the keys"
    );
}

/// Tab hands the keys back to the file list, which a fullscreen viewer hides —
/// so it also drops the viewer back to its half.
#[test]
fn tab_out_of_a_fullscreen_viewer_restores_the_file_list() {
    let model = model_with_two_files();
    let (model, _) = update(model, Message::ViewFile);
    let (model, _) = update(model, Message::NextPanel);
    let (model, _) = update(model, Message::ToggleFileViewFullscreen);
    assert_eq!(model.file_view_focus, ViewerFocus::Fullscreen);

    let (model, _) = update(model, Message::NextPanel);
    assert_eq!(model.file_view_focus, ViewerFocus::FileList);
}

/// Closing a fullscreen viewer leaves nothing behind: reopening it starts back
/// on its half of the screen.
#[test]
fn closing_a_fullscreen_viewer_clears_fullscreen() {
    let model = model_with_two_files();
    let (model, _) = update(model, Message::ViewFile);
    let (model, _) = update(model, Message::NextPanel);
    let (model, _) = update(model, Message::ToggleFileViewFullscreen);

    let (model, _) = update(model, Message::Close(Surface::FileView));
    assert!(model.file_view.is_none());
    assert_eq!(model.file_view_focus, ViewerFocus::FileList);
}

/// Closing the viewer also drops its focus, so the file list keeps the keys.
#[test]
fn closing_the_viewer_returns_focus_to_the_file_list() {
    let model = model_with_two_files();
    let (model, _) = update(model, Message::ViewFile);
    let (model, _) = update(model, Message::NextPanel);
    let (model, _) = update(model, Message::Close(Surface::FileView));
    assert!(model.file_view.is_none());
    assert!(!model.file_view_focus.has_keys());
}

//! The viewer's file-info header for every format, not only the hex view.
//!
//! `tui-view` pins a header with what the OS knows about the file — the
//! application that opens it, its size and its dates — over the views that ask
//! for one, which out of the box is only the hex view. [`InfoHeader`] wraps any
//! view and lends it the hex view's header, so `i` in the viewer can show the
//! same facts over a Markdown page or a source file.

use std::path::Path;
use std::sync::Arc;

use ratatui::text::Text;
use tui_view::{FileInfo, FormatView, plugins::hex::HexView};

/// A view that renders exactly like the one it wraps, but always has a file
/// header: the wrapped view's own, or the hex view's when it has none.
pub struct InfoHeader {
    inner: Arc<dyn FormatView>,
    fallback: HexView,
}

/// `view`, with a file header whatever its format.
pub fn wrap(view: Arc<dyn FormatView>) -> Arc<dyn FormatView> {
    Arc::new(InfoHeader {
        inner: view,
        fallback: HexView::new(),
    })
}

impl FormatView for InfoHeader {
    fn name(&self) -> &'static str {
        self.inner.name()
    }

    fn extensions(&self) -> &[&str] {
        self.inner.extensions()
    }

    fn render(&self, content: &str, width: u16) -> Text<'static> {
        self.inner.render(content, width)
    }

    fn render_bytes(&self, bytes: &[u8], width: u16) -> Text<'static> {
        self.inner.render_bytes(bytes, width)
    }

    fn file_header(&self, info: &FileInfo, width: u16) -> Option<Text<'static>> {
        self.inner
            .file_header(info, width)
            .or_else(|| self.fallback.file_header(info, width))
    }

    fn matches(&self, path: &Path) -> bool {
        self.inner.matches(path)
    }

    fn matches_content(&self, bytes: &[u8]) -> bool {
        self.inner.matches_content(bytes)
    }
}

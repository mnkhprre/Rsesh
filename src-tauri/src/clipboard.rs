//! Native OS clipboard integration (`arboard`) for Unicode 17, MdC, SVG, and RGBA images.

use std::borrow::Cow;

use arboard::{Clipboard, ImageData};

use crate::export::png::RenderedPng;

/// Writes plain UTF-8 text (MdC, Unicode 17, or SVG markup) to the OS clipboard.
pub fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    let mut clipboard =
        Clipboard::new().map_err(|e| format!("Failed to access system clipboard: {e}"))?;
    clipboard
        .set_text(text.to_string())
        .map_err(|e| format!("Failed to copy text to clipboard: {e}"))
}

/// Writes a rendered RGBA hieroglyphic image directly to the OS clipboard.
pub fn copy_rgba_image_to_clipboard(rendered: &RenderedPng) -> Result<(), String> {
    let mut clipboard =
        Clipboard::new().map_err(|e| format!("Failed to access system clipboard: {e}"))?;
    let image = ImageData {
        width: rendered.width as usize,
        height: rendered.height as usize,
        bytes: Cow::Borrowed(&rendered.rgba),
    };
    clipboard
        .set_image(image)
        .map_err(|e| format!("Failed to copy hieroglyphic image to clipboard: {e}"))
}

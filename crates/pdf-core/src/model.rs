//! The document model shared with the frontend.
//!
//! Source of truth is always: **original PDF bytes + list of [`Edit`]s**.
//! The frontend never rebuilds a PDF from this model.
//!
//! TypeScript types are generated from these structs by `ts-rs` when running
//! `cargo test` → `packages/pdf-wasm/types/core.ts`. Commit the generated file.
//!
//! Coordinates: PDF user space — points (1/72 inch), origin bottom-left of the page.
//! Pages are 0-based indices.

use serde::{Deserialize, Serialize};

/// Basic, non-sensitive facts about a document. Safe to include in error logs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "core.ts"))]
pub struct DocumentInfo {
    pub version: String,
    #[cfg_attr(test, ts(type = "number"))]
    pub page_count: usize,
    /// `/Producer` from the Info dictionary, e.g. "Microsoft Word" — very useful for debugging.
    pub producer: Option<String>,
    #[cfg_attr(test, ts(type = "number"))]
    pub size_bytes: usize,
}

/// Axis-aligned rectangle in PDF user space.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "core.ts"))]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Geometry of one page. Boxes are in PDF user space, *before* rotation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "core.ts"))]
pub struct PageInfo {
    /// 0-based page index.
    #[cfg_attr(test, ts(type = "number"))]
    pub index: usize,
    /// Full page area (`/MediaBox`, possibly inherited).
    pub media_box: Rect,
    /// Visible area: `/CropBox` (default = MediaBox) clipped to the MediaBox.
    pub crop_box: Rect,
    /// Clockwise rotation for display: 0, 90, 180 or 270.
    #[cfg_attr(test, ts(type = "0 | 90 | 180 | 270"))]
    pub rotation: u16,
}

/// How a paragraph's lines are laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "core.ts"))]
pub enum TextAlign {
    Left,
    Right,
    Center,
    /// Both edges straight, except the last line.
    Justify,
}

/// One line of a paragraph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "core.ts"))]
pub struct TextLineBox {
    /// Where the baseline starts (the first glyph's origin), in PDF space.
    #[cfg_attr(test, ts(type = "[number, number]"))]
    pub baseline: [f64; 2],
    /// From the baseline start to the end of the last visible glyph (pt).
    pub width: f64,
    pub text: String,
}

/// Something on a page the user can select.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "core.ts"))]
pub enum PageElement {
    /// A paragraph (one or more lines laid out as a block).
    Text {
        id: String,
        #[cfg_attr(test, ts(type = "number"))]
        page: usize,
        bbox: Rect,
        /// The lines joined with spaces.
        text: String,
        font_size: f64,
        /// The text in pieces of one style each (`**Bold** and plain`); joined = `text`.
        spans: Vec<TextSpan>,
        /// Direction of the baseline in degrees, counter-clockwise (0 = normal text).
        angle: f64,
        /// The lines as they are on the page — lets the editor put its text exactly there.
        lines: Vec<TextLineBox>,
        align: TextAlign,
        /// Distance between baselines (pt).
        leading: f64,
        /// The block's left edge and width (pt); the first line starts `indent` further right.
        left: f64,
        width: f64,
        indent: f64,
    },
    Image {
        id: String,
        #[cfg_attr(test, ts(type = "number"))]
        page: usize,
        bbox: Rect,
    },
}

/// A piece of a text line in one font and color.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "core.ts"))]
pub struct TextSpan {
    pub text: String,
    /// The font as the PDF names it, e.g. `Arial-BoldMT` (no subset tag) — lets the
    /// editor type in a look-alike font.
    pub font_name: Option<String>,
    /// Fill color as CSS `#rrggbb`.
    pub color: String,
}

/// New text for a piece of a line, in the style of the line's span number `style`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "core.ts"))]
pub struct EditSpan {
    pub text: String,
    #[cfg_attr(test, ts(type = "number"))]
    pub style: usize,
}

/// A change requested by the user. Applied on top of the original bytes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "core.ts"))]
pub enum Edit {
    /// Replace the text of a line (a `PageElement::Text`), piece by piece, each piece in
    /// the style of one of the line's original spans. No text at all deletes the line.
    EditText {
        element_id: String,
        spans: Vec<EditSpan>,
    },
    /// Move / uniformly scale an existing image to a new bounding box.
    TransformImage { element_id: String, bbox: Rect },
}

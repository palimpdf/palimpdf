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

/// Something on a page the user can select.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "core.ts"))]
pub enum PageElement {
    Text {
        id: String,
        #[cfg_attr(test, ts(type = "number"))]
        page: usize,
        bbox: Rect,
        text: String,
        font_size: f64,
    },
    Image {
        id: String,
        #[cfg_attr(test, ts(type = "number"))]
        page: usize,
        bbox: Rect,
    },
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
    /// MVP: cover an area with a white box and draw new text on top.
    OverlayText {
        #[cfg_attr(test, ts(type = "number"))]
        page: usize,
        cover: Rect,
        text: String,
        font_size: f64,
    },
    /// Move / uniformly scale an existing image to a new bounding box.
    TransformImage { element_id: String, bbox: Rect },
}

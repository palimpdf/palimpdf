//! Fonts — needed to turn glyph codes into text and to measure text.
//!
//! Planned:
//! - simple fonts: `/Encoding` + `/Differences`, standard 14 fonts and their metrics
//! - composite (Type0/CID) fonts: CMaps
//! - `/ToUnicode` CMap parsing (code → Unicode)
//! - glyph widths (`/Widths`, `/W`) for bounding boxes and layout
//! - later: embedding a full font for overlay text (with subsetting)
//!
//! Nothing here yet — the module exists so the pipeline shape is clear from day one.

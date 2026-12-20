//! Stage 3 — **extract**. Interpreter events → selectable [`PageElement`]s.
//!
//! Implemented: images drawn directly in the page content; text lines ([`text`]) grouped
//! into paragraphs ([`paragraphs`]);
//! text runs (one per show operator — an inspection view).
//! TODO: paragraphs, images and text inside Form XObjects.

pub(crate) mod paragraphs;
pub(crate) mod text;

use lopdf::Object;
use serde::Serialize;

use crate::content::{self, Event, Matrix};
use crate::fonts::{self, FontMap};
use crate::{Document, PageElement, PdfError, TextLineBox, TextSpan};

/// An image drawn on a page, and where in the content stream it is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ImageHit {
    /// Index of the `Do` operator in the page's operation list.
    pub op_index: usize,
    /// Transformation the image is drawn with (unit square → page).
    pub ctm: Matrix,
}

/// Element id of the `image_no`-th image on a page, e.g. `p0-img2`.
/// `edit` parses these back — keep both in sync.
pub(crate) fn image_id(page: usize, image_no: usize) -> String {
    format!("p{page}-img{image_no}")
}

/// Element id of the `no`-th paragraph on a page, e.g. `p0-txt3`.
pub(crate) fn text_id(page: usize, no: usize) -> String {
    format!("p{page}-txt{no}")
}

/// All selectable elements on a page (0-based page index): paragraphs first, then
/// images (so images, which can be dragged, are on top of the text in the editor).
pub fn page_elements(doc: &Document, page: usize) -> Result<Vec<PageElement>, PdfError> {
    let ops = content::ops::from_operations(&doc.page_operations(page)?);
    let fonts = fonts::page_fonts(doc, page)?;
    let events = content::interpret(&ops, &fonts);

    let mut elements: Vec<PageElement> = paragraphs::paragraphs(text::lines(&events))
        .into_iter()
        .enumerate()
        .map(|(no, p)| {
            let matrix = p.matrix();
            PageElement::Text {
                id: text_id(page, no),
                page,
                bbox: round_rect(p.bbox()),
                spans: p
                    .segments
                    .iter()
                    .map(|segment| TextSpan {
                        text: segment.text.clone(),
                        font_name: segment
                            .font
                            .as_ref()
                            .and_then(|f| fonts.get(f))
                            .and_then(|f| f.base_font.clone()),
                        color: css_color(segment.fill),
                    })
                    .collect(),
                angle: round(matrix.b.atan2(matrix.a).to_degrees()) + 0.0, // no -0
                lines: p
                    .lines
                    .iter()
                    .map(|line| TextLineBox {
                        baseline: [round(line.matrix.e), round(line.matrix.f)],
                        width: round(line.width),
                        text: line.text.clone(),
                    })
                    .collect(),
                align: p.align,
                leading: round(p.leading),
                left: round(p.left),
                width: round(p.width),
                indent: round(p.indent),
                font_size: round(p.font_size()),
                text: p.text,
            }
        })
        .collect();
    elements.extend(
        images(doc, page, &events)?
            .into_iter()
            .enumerate()
            .map(|(image_no, hit)| PageElement::Image {
                id: image_id(page, image_no),
                page,
                bbox: round_rect(hit.ctm.unit_square_bbox()),
            }),
    );
    Ok(elements)
}

/// Images drawn directly in the page content, in drawing order.
pub(crate) fn page_images(doc: &Document, page: usize) -> Result<Vec<ImageHit>, PdfError> {
    let ops = content::ops::from_operations(&doc.page_operations(page)?);
    // Fonts only move text around; image positions don't depend on them.
    images(doc, page, &content::interpret(&ops, &FontMap::new()))
}

fn images(doc: &Document, page: usize, events: &[Event]) -> Result<Vec<ImageHit>, PdfError> {
    let mut hits = Vec::new();
    for event in events {
        if let Event::XObject {
            name,
            ctm,
            op_index,
        } = event
            && is_image_xobject(doc, page, name)?
        {
            hits.push(ImageHit {
                op_index: *op_index,
                ctm: *ctm,
            });
        }
    }
    Ok(hits)
}

/// One text show operator as found on the page. A debugging/inspection view of what
/// the interpreter sees — the editor works with text lines instead.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextRun {
    /// Index of the show operator in the page's operation list.
    pub op_index: usize,
    /// Font resource name, e.g. `"F1"`.
    pub font: Option<String>,
    /// Where the baseline starts, in page space (points).
    pub x: f64,
    pub y: f64,
    /// Where the baseline ends (= where the next glyph would start).
    pub end_x: f64,
    pub end_y: f64,
    /// Font size as it appears on the page (after `Tm` and `cm` scaling).
    pub size: f64,
    /// Decoded text; U+FFFD for glyphs the font doesn't explain.
    pub text: String,
}

/// All text show operators on a page, in drawing order.
pub fn page_text_runs(doc: &Document, page: usize) -> Result<Vec<TextRun>, PdfError> {
    let ops = content::ops::from_operations(&doc.page_operations(page)?);
    let fonts = fonts::page_fonts(doc, page)?;
    let runs = content::interpret(&ops, &fonts)
        .into_iter()
        .filter_map(|event| match event {
            Event::Text {
                font,
                matrix,
                end,
                text,
                op_index,
                ..
            } => Some(TextRun {
                op_index,
                font,
                x: round(matrix.e),
                y: round(matrix.f),
                end_x: round(end.e),
                end_y: round(end.f),
                size: round(matrix.c.hypot(matrix.d)),
                text,
            }),
            Event::XObject { .. } => None,
        })
        .collect();
    Ok(runs)
}

/// Round to 1/1000 pt so snapshots don't change because of float noise.
fn round(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// A fill color as CSS `#rrggbb` (CMYK converted naively; unknown → black).
fn css_color(fill: content::FillColor) -> String {
    use content::FillColor;
    let [r, g, b] = match fill {
        FillColor::Gray(g) => [g; 3],
        FillColor::Rgb(rgb) => rgb,
        FillColor::Cmyk([c, m, y, k]) => [c, m, y].map(|v| (1.0 - v) * (1.0 - k)),
        FillColor::Other => [0.0; 3],
    };
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b))
}

fn round_rect(r: crate::Rect) -> crate::Rect {
    crate::Rect {
        x: round(r.x),
        y: round(r.y),
        width: round(r.width),
        height: round(r.height),
    }
}

/// Is `/Name` in the page's `/XObject` resources an image (vs. a form)?
fn is_image_xobject(doc: &Document, page: usize, name: &str) -> Result<bool, PdfError> {
    for resources in doc.page_resources(page)? {
        let Some(xobjects) = resources
            .get(b"XObject")
            .ok()
            .and_then(|o| doc.resolve(o))
            .and_then(|o| o.as_dict().ok())
        else {
            continue;
        };
        if let Some(Object::Stream(stream)) = xobjects
            .get(name.as_bytes())
            .ok()
            .and_then(|o| doc.resolve(o))
        {
            return Ok(matches!(stream.dict.get(b"Subtype"), Ok(Object::Name(n)) if n == b"Image"));
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::FillColor;

    #[test]
    fn fill_colors_as_css() {
        assert_eq!(css_color(FillColor::Gray(0.0)), "#000000");
        assert_eq!(css_color(FillColor::Gray(0.5)), "#808080");
        assert_eq!(css_color(FillColor::Rgb([1.0, 0.0, 0.2])), "#ff0033");
        assert_eq!(css_color(FillColor::Cmyk([0.0, 1.0, 1.0, 0.0])), "#ff0000");
        assert_eq!(css_color(FillColor::Other), "#000000");
    }
}

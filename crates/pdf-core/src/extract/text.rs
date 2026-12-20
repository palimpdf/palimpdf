//! Text lines — glyphs grouped into the lines a reader sees.
//!
//! PDFs don't store lines or words. Producers draw text in any pieces they like:
//! Chrome draws one glyph per `Tj`, LaTeX draws a line as `[(Hello)-333(world)] TJ` with
//! no space character at all, Word draws runs per font. So we work glyph by glyph, in
//! drawing order, and look at *where* each glyph lands:
//!
//! ```text
//!   Hel lo   wor ld          next glyph continues the line when it is
//!   ─────────────────        - on the same baseline (± ½ em, so super/subscripts stay),
//!   ↑   ↑    ↑               - going the same direction,
//!   gaps < 0.15 em: nothing  - not too far back (−½ em) or ahead (1 em: another column).
//!   gap ≥ 0.15 em: a space   A visible gap without a space glyph becomes a space.
//! ```
//!
//! TODO: paragraphs (lines → blocks), reading order for multi-column pages,
//! invisible text (`3 Tr`, OCR layers).

use crate::Rect;
use crate::content::{Event, FillColor, Matrix};

/// Gap (in em) from which two glyphs are separate words.
const WORD_GAP: f64 = 0.15;
/// Gap (in em) from which a glyph no longer belongs to the line (next column, table cell).
const LINE_GAP: f64 = 1.0;
/// How far back (in em) a glyph may start and still continue the line (tight kerning).
const OVERLAP: f64 = 0.5;
/// Distance (in em) from the baseline that still counts as the same line.
const BASELINE_SHIFT: f64 = 0.5;

/// A line of text on a page.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TextLine {
    pub text: String,
    /// Axis-aligned box around the glyphs, from descent to ascent.
    pub bbox: Rect,
    /// Font size on the page (of the line's first visible glyph).
    pub font_size: f64,
    /// Show operators the glyphs come from, in drawing order, without repeats.
    pub ops: Vec<usize>,
    /// Every glyph of the line (blanks included) as (op index, glyph index in that op).
    pub glyphs: Vec<(usize, usize)>,
    /// Text rendering matrix of the first glyph: where and how big the line starts.
    pub matrix: Matrix,
    /// Unit vector along the baseline.
    pub dir: (f64, f64),
    /// Length of the baseline from the first glyph's origin to the end of the last
    /// visible glyph (trailing blanks don't count).
    pub width: f64,
    /// The text cut where the font or color changes (`**Bold** and plain`), in order;
    /// joined they are `text`. Never empty.
    pub segments: Vec<Segment>,
}

/// A piece of a line in one font and color.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Segment {
    pub text: String,
    /// Font resource name.
    pub font: Option<String>,
    pub fill: FillColor,
}

/// One glyph with everything grouping needs, in page space.
struct Placed<'a> {
    text: &'a str,
    origin: (f64, f64),
    end: (f64, f64),
    /// Unit vector along the baseline.
    dir: (f64, f64),
    /// Font size on the page.
    size: f64,
    /// Corners of the glyph's box: baseline ± ascent / descent.
    corners: [(f64, f64); 4],
    op_index: usize,
    glyph_index: usize,
    matrix: Matrix,
    font: Option<&'a str>,
    fill: FillColor,
}

/// Group the text events of a page into lines.
pub(crate) fn lines(events: &[Event]) -> Vec<TextLine> {
    let mut lines = Vec::new();
    let mut current: Option<LineBuilder> = None;

    for glyph in events.iter().flat_map(placed) {
        if let Some(line) = current.as_mut()
            && line.accepts(&glyph)
        {
            line.push(&glyph);
            continue;
        }
        if let Some(line) = current.take().and_then(LineBuilder::finish) {
            lines.push(line);
        }
        // A line never starts with blanks.
        if !glyph.text.trim().is_empty() {
            current = Some(LineBuilder::new(&glyph));
        }
    }
    if let Some(line) = current.and_then(LineBuilder::finish) {
        lines.push(line);
    }
    lines
}

/// Glyphs of a text event, placed on the page.
fn placed(event: &Event) -> Vec<Placed<'_>> {
    let Event::Text {
        font,
        matrix,
        glyphs,
        ascent,
        descent,
        fill,
        op_index,
        ..
    } = event
    else {
        return Vec::new();
    };
    let Matrix { a, b, c, d, .. } = *matrix;
    let size = c.hypot(d);
    let length = a.hypot(b);
    if size < 1e-9 || length < 1e-9 {
        return Vec::new(); // squashed to nothing: invisible
    }
    let dir = (a / length, b / length);
    let up = |p: (f64, f64), em: f64| (p.0 + c * em / 1000.0, p.1 + d * em / 1000.0);

    glyphs
        .iter()
        .enumerate()
        .map(|(glyph_index, g)| Placed {
            text: &g.text,
            origin: g.origin,
            end: g.end,
            dir,
            size,
            corners: [
                up(g.origin, *ascent),
                up(g.origin, *descent),
                up(g.end, *ascent),
                up(g.end, *descent),
            ],
            op_index: *op_index,
            glyph_index,
            matrix: Matrix {
                e: g.origin.0,
                f: g.origin.1,
                ..*matrix
            },
            font: font.as_deref(),
            fill: *fill,
        })
        .collect()
}

struct LineBuilder {
    text: String,
    /// Where the line starts and which way it goes.
    anchor: (f64, f64),
    dir: (f64, f64),
    font_size: f64,
    /// Position of the pen along the baseline, measured from `anchor`.
    end: f64,
    min: (f64, f64),
    max: (f64, f64),
    ops: Vec<usize>,
    glyphs: Vec<(usize, usize)>,
    matrix: Matrix,
    segments: Vec<Segment>,
    /// Like `end`, but only up to the last visible glyph.
    visible_end: f64,
}

impl LineBuilder {
    fn new(glyph: &Placed) -> Self {
        let mut line = LineBuilder {
            text: String::new(),
            anchor: glyph.origin,
            dir: glyph.dir,
            font_size: glyph.size,
            end: 0.0,
            min: (f64::INFINITY, f64::INFINITY),
            max: (f64::NEG_INFINITY, f64::NEG_INFINITY),
            ops: Vec::new(),
            glyphs: Vec::new(),
            matrix: glyph.matrix,
            segments: Vec::new(),
            visible_end: 0.0,
        };
        line.push(glyph);
        line
    }

    /// (along the baseline, away from the baseline) of a point, relative to the anchor.
    fn local(&self, p: (f64, f64)) -> (f64, f64) {
        let (dx, dy) = (p.0 - self.anchor.0, p.1 - self.anchor.1);
        (
            dx * self.dir.0 + dy * self.dir.1,
            -dx * self.dir.1 + dy * self.dir.0,
        )
    }

    fn accepts(&self, glyph: &Placed) -> bool {
        let same_dir = self.dir.0 * glyph.dir.0 + self.dir.1 * glyph.dir.1 > 0.99;
        let em = self.font_size.max(glyph.size);
        let (along, across) = self.local(glyph.origin);
        let gap = along - self.end;
        same_dir
            && across.abs() <= BASELINE_SHIFT * em
            && gap >= -OVERLAP * em
            && gap <= LINE_GAP * em
    }

    fn push(&mut self, glyph: &Placed) {
        let (along, _) = self.local(glyph.origin);
        let gap = along - self.end;
        let blank_around =
            self.text.ends_with(char::is_whitespace) || glyph.text.starts_with(char::is_whitespace);
        if !self.text.is_empty()
            && gap >= WORD_GAP * self.font_size.max(glyph.size)
            && !blank_around
        {
            self.text.push(' ');
            if let Some(last) = self.segments.last_mut() {
                last.text.push(' '); // a gap belongs to the text before it
            }
        }
        push_normalized(&mut self.text, glyph.text);
        let same_style = self
            .segments
            .last()
            .is_some_and(|last| last.font.as_deref() == glyph.font && last.fill == glyph.fill);
        if !same_style {
            self.segments.push(Segment {
                text: String::new(),
                font: glyph.font.map(str::to_owned),
                fill: glyph.fill,
            });
        }
        if let Some(last) = self.segments.last_mut() {
            push_normalized(&mut last.text, glyph.text);
        }
        self.end = self.end.max(self.local(glyph.end).0);
        if !glyph.text.trim().is_empty() {
            self.visible_end = self.visible_end.max(self.local(glyph.end).0);
        }
        for (x, y) in glyph.corners {
            self.min = (self.min.0.min(x), self.min.1.min(y));
            self.max = (self.max.0.max(x), self.max.1.max(y));
        }
        if self.ops.last() != Some(&glyph.op_index) {
            self.ops.push(glyph.op_index);
        }
        self.glyphs.push((glyph.op_index, glyph.glyph_index));
    }

    fn finish(mut self) -> Option<TextLine> {
        let text = self.text.trim_end().to_owned();
        // Trailing blanks go, and with them segments that were only blanks.
        while let Some(last) = self.segments.last_mut() {
            let kept = last.text.trim_end().len();
            last.text.truncate(kept);
            if !last.text.is_empty() {
                break;
            }
            self.segments.pop();
        }
        (!text.is_empty()).then_some(TextLine {
            text,
            bbox: Rect {
                x: self.min.0,
                y: self.min.1,
                width: self.max.0 - self.min.0,
                height: self.max.1 - self.min.1,
            },
            font_size: self.font_size,
            ops: self.ops,
            glyphs: self.glyphs,
            matrix: self.matrix,
            dir: self.dir,
            width: self.visible_end,
            segments: self.segments,
        })
    }
}

/// Append text, spelling out typographic ligatures (`ﬁ` → `fi`) so the line reads, searches
/// and edits like what the user sees.
fn push_normalized(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '\u{FB00}' => out.push_str("ff"),
            '\u{FB01}' => out.push_str("fi"),
            '\u{FB02}' => out.push_str("fl"),
            '\u{FB03}' => out.push_str("ffi"),
            '\u{FB04}' => out.push_str("ffl"),
            '\u{FB05}' | '\u{FB06}' => out.push_str("st"),
            ch => out.push(ch),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ShownGlyph;

    /// A text event at `(x, y)`, size 10, 0.5 em per glyph; `gaps[i]` em of extra
    /// space before glyph `i` (like a `TJ` number). Ascent 800, descent −200.
    fn event(op_index: usize, x: f64, y: f64, text: &str, gaps: &[f64]) -> Event {
        let mut pen = x;
        let glyphs = text
            .chars()
            .enumerate()
            .map(|(i, ch)| {
                pen += gaps.get(i).copied().unwrap_or(0.0) * 10.0;
                let origin = (pen, y);
                pen += 5.0;
                ShownGlyph {
                    text: ch.to_string(),
                    code: ch.to_string().into_bytes(),
                    origin,
                    end: (pen, y),
                    advance: 0.5,
                }
            })
            .collect();
        Event::Text {
            font: None,
            matrix: Matrix::new(10.0, 0.0, 0.0, 10.0, x, y),
            end: Matrix::new(10.0, 0.0, 0.0, 10.0, pen, y),
            text: text.into(),
            bytes: text.into(),
            glyphs,
            font_size: 10.0,
            horizontal_scaling: 1.0,
            fill: FillColor::default(),
            ascent: 800.0,
            descent: -200.0,
            op_index,
        }
    }

    fn texts(events: &[Event]) -> Vec<String> {
        lines(events).into_iter().map(|l| l.text).collect()
    }

    #[test]
    fn one_glyph_per_operator_is_still_one_line() {
        // Chrome: every glyph its own Tj, positioned exactly after the previous one.
        let events: Vec<Event> = "Hello"
            .chars()
            .enumerate()
            .map(|(i, ch)| event(i, 72.0 + 5.0 * i as f64, 700.0, &ch.to_string(), &[]))
            .collect();
        let lines = lines(&events);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Hello");
        assert_eq!(lines[0].ops, vec![0, 1, 2, 3, 4]);
        assert_eq!(
            lines[0].bbox,
            Rect {
                x: 72.0,
                y: 698.0,
                width: 25.0,
                height: 10.0
            }
        );
    }

    #[test]
    fn visible_gaps_become_spaces() {
        // LaTeX: [(Hello)-333(world)] TJ — no space glyph, just a gap. Kerning is not a gap.
        let events = [event(
            0,
            72.0,
            700.0,
            "Helloworld",
            &[0.0, 0.0, -0.05, 0.0, 0.0, 0.333],
        )];
        assert_eq!(texts(&events), vec!["Hello world"]);
    }

    #[test]
    fn segments_follow_font_and_color_changes() {
        let mut bold = event(0, 72.0, 700.0, "Bold", &[]);
        let mut plain = event(1, 92.0, 700.0, "and plain", &[0.3]);
        let mut red = event(2, 140.0, 700.0, "red ", &[]);
        if let Event::Text { font, .. } = &mut bold {
            *font = Some("F2".into());
        }
        if let Event::Text { font, .. } = &mut plain {
            *font = Some("F1".into());
        }
        if let Event::Text { font, fill, .. } = &mut red {
            *font = Some("F1".into());
            *fill = FillColor::Rgb([1.0, 0.0, 0.0]);
        }
        let lines = lines(&[bold, plain, red]);
        let segments: Vec<(&str, Option<&str>)> = lines[0]
            .segments
            .iter()
            .map(|s| (s.text.as_str(), s.font.as_deref()))
            .collect();
        assert_eq!(lines[0].text, "Bold and plainred");
        assert_eq!(
            segments,
            vec![
                ("Bold ", Some("F2")),
                ("and plain", Some("F1")),
                ("red", Some("F1"))
            ]
        );
        assert_eq!(lines[0].segments[2].fill, FillColor::Rgb([1.0, 0.0, 0.0]));
    }

    #[test]
    fn ligatures_are_spelled_out() {
        let events = [event(0, 72.0, 700.0, "eﬃcient ﬁ", &[])];
        assert_eq!(texts(&events), vec!["efficient fi"]);
    }

    #[test]
    fn real_spaces_are_not_doubled() {
        let events = [
            event(0, 72.0, 700.0, "Hello ", &[]),
            event(1, 72.0 + 30.0 + 3.0, 700.0, "world", &[]), // 0.3 em gap after the space
        ];
        assert_eq!(texts(&events), vec!["Hello world"]);
    }

    #[test]
    fn new_baseline_new_line() {
        let events = [
            event(0, 72.0, 700.0, "First", &[]),
            event(1, 72.0, 686.0, "Second", &[]),
            event(2, 102.0, 689.0, "x", &[]), // superscript-ish shift of 0.3 em stays
        ];
        assert_eq!(texts(&events), vec!["First", "Secondx"]);
    }

    #[test]
    fn far_gaps_and_going_back_split_lines() {
        let events = [
            event(0, 72.0, 700.0, "Name", &[]),
            event(1, 300.0, 700.0, "Price", &[]), // another column on the same baseline
            event(2, 72.0, 700.0, "Name", &[]),   // drawn again from the start (fake bold)
        ];
        assert_eq!(texts(&events), vec!["Name", "Price", "Name"]);
    }

    #[test]
    fn blank_lines_are_dropped_and_lines_are_trimmed() {
        let events = [
            event(0, 72.0, 700.0, "   ", &[]),
            event(1, 72.0, 680.0, "  text  ", &[]),
        ];
        let lines = lines(&events);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "text");
        assert_eq!(
            lines[0].bbox.x, 82.0,
            "the box starts at the first visible glyph"
        );
        // Leading blanks belong to no line; trailing ones do (an edit removes them too).
        assert_eq!(lines[0].glyphs, (2..8).map(|g| (1, g)).collect::<Vec<_>>());
        assert_eq!(
            lines[0].matrix,
            Matrix::new(10.0, 0.0, 0.0, 10.0, 82.0, 680.0)
        );
    }

    #[test]
    fn rotated_text_keeps_its_direction() {
        // Text going up the page (rotated 90°): matrix [0 10 −10 0 x y].
        let mut e = event(0, 100.0, 100.0, "Up", &[]);
        if let Event::Text { matrix, glyphs, .. } = &mut e {
            *matrix = Matrix::new(0.0, 10.0, -10.0, 0.0, 100.0, 100.0);
            for (i, g) in glyphs.iter_mut().enumerate() {
                g.origin = (100.0, 100.0 + 5.0 * i as f64);
                g.end = (100.0, 105.0 + 5.0 * i as f64);
            }
        }
        let lines = lines(&[e]);
        assert_eq!(lines[0].text, "Up");
        assert_eq!(
            lines[0].bbox,
            Rect {
                x: 92.0,
                y: 100.0,
                width: 10.0,
                height: 10.0
            }
        );
    }
}

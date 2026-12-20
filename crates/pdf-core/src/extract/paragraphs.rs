//! Paragraphs — text lines grouped into the blocks a reader sees.
//!
//! A PDF has no paragraphs, only lines at positions. Consecutive lines (in drawing order)
//! belong together when they look like one block of text:
//!
//! ```text
//!     Wynajmujący oddaje Najemcy do    ← first line may be indented
//! używania lokal mieszkalny położony   ← same font size,
//! w Gdańsku przy ulicy Długiej, a      ← the same distance between baselines (leading),
//! Najemca zobowiązuje się płacić.      ← and the same left edge, or centre, or right edge
//!
//! Czynsz płatny jest z góry do…        ← a bigger gap (or an indent) starts a new one
//! ```
//!
//! The alignment (left, right, centre, justified) is read from the edges, so an edited
//! paragraph can be laid out again the same way (`edit::text`).
//!
//! TODO: columns (reading order), lists (a bullet is its own "line"), paragraphs without
//! any visible break between them, rotated text (only horizontal lines are grouped).

use super::text::{Segment, TextLine};
use crate::content::Matrix;
use crate::{Rect, TextAlign};

/// How far edges may differ (in em) and still count as aligned.
const EDGE: f64 = 0.4;
/// The most a first line may be indented, in em.
const MAX_INDENT: f64 = 6.0;
/// Baseline distances (in em) that can be within one paragraph.
const MIN_LEADING: f64 = 0.9;
const MAX_LEADING: f64 = 1.8;
/// How much the leading may vary within a paragraph, in em.
const LEADING_TOLERANCE: f64 = 0.1;

/// A paragraph: one or more lines laid out as one block.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Paragraph {
    pub lines: Vec<TextLine>,
    pub align: TextAlign,
    /// Distance between baselines (pt). For a single line: 1.2 × font size.
    pub leading: f64,
    /// The block's left edge (x) and width (pt) — where lines are laid out.
    pub left: f64,
    pub width: f64,
    /// How much further right the first line starts (pt).
    pub indent: f64,
    /// The lines' text joined with spaces (a word hyphenated at a line end is joined).
    pub text: String,
    /// The lines' segments joined the same way; neighbours in the same style merged.
    pub segments: Vec<Segment>,
}

impl Paragraph {
    pub fn font_size(&self) -> f64 {
        self.lines[0].font_size
    }

    /// Text rendering matrix where the first line starts.
    pub fn matrix(&self) -> Matrix {
        self.lines[0].matrix
    }

    pub fn bbox(&self) -> Rect {
        let (mut x0, mut y0) = (f64::INFINITY, f64::INFINITY);
        let (mut x1, mut y1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for line in &self.lines {
            x0 = x0.min(line.bbox.x);
            y0 = y0.min(line.bbox.y);
            x1 = x1.max(line.bbox.x + line.bbox.width);
            y1 = y1.max(line.bbox.y + line.bbox.height);
        }
        Rect {
            x: x0,
            y: y0,
            width: x1 - x0,
            height: y1 - y0,
        }
    }

    /// Every glyph of every line: (op index, glyph index in that op).
    pub fn glyphs(&self) -> impl Iterator<Item = &(usize, usize)> {
        self.lines.iter().flat_map(|line| &line.glyphs)
    }
}

/// Group lines (in drawing order) into paragraphs.
pub(crate) fn paragraphs(lines: Vec<TextLine>) -> Vec<Paragraph> {
    let mut groups: Vec<Vec<TextLine>> = Vec::new();
    for line in lines {
        match groups.last_mut() {
            Some(group) if continues(group, &line) => group.push(line),
            _ => groups.push(vec![line]),
        }
    }
    groups.into_iter().map(paragraph).collect()
}

fn horizontal(line: &TextLine) -> bool {
    line.dir.0 > 0.999
}

fn x(line: &TextLine) -> f64 {
    line.matrix.e
}

fn right(line: &TextLine) -> f64 {
    line.matrix.e + line.width
}

fn baseline(line: &TextLine) -> f64 {
    line.matrix.f
}

/// Does `line` continue the paragraph made of `group` so far?
fn continues(group: &[TextLine], line: &TextLine) -> bool {
    let first = &group[0];
    let prev = &group[group.len() - 1];
    let em = first.font_size;
    if !horizontal(first) || !horizontal(line) || (line.font_size - em).abs() > 0.1 * em {
        return false;
    }

    let gap = baseline(prev) - baseline(line);
    if !(MIN_LEADING * em..=MAX_LEADING * em).contains(&gap) {
        return false;
    }
    if group.len() >= 2 {
        let leading = baseline(&group[0]) - baseline(&group[1]);
        if (gap - leading).abs() > LEADING_TOLERANCE * em {
            return false;
        }
    }

    let near = |a: f64, b: f64| (a - b).abs() <= EDGE * em;
    let center = |l: &TextLine| x(l) + l.width / 2.0;
    if group.len() == 1 {
        // Second line: left edges meet (the first line may be indented), or centres, or rights.
        let indent = x(first) - x(line);
        (-EDGE * em..=MAX_INDENT * em).contains(&indent)
            || near(center(first), center(line))
            || near(right(first), right(line))
    } else {
        // Later lines: aligned the way the first two are. (So in a left-aligned
        // paragraph an indented line starts a new one.)
        let second = &group[1];
        let indent = x(first) - x(second);
        if near(x(first), x(second)) || (!near(center(first), center(second)) && indent > 0.0) {
            near(x(line), x(second))
        } else if near(center(first), center(second)) {
            near(center(line), center(first))
        } else {
            near(right(line), right(first))
        }
    }
}

fn paragraph(lines: Vec<TextLine>) -> Paragraph {
    let em = lines[0].font_size;
    let near = |a: f64, b: f64| (a - b).abs() <= EDGE * em;
    let (text, segments) = join(&lines);

    if lines.len() == 1 {
        let line = &lines[0];
        return Paragraph {
            align: TextAlign::Left,
            leading: 1.2 * em,
            left: x(line),
            width: line.width,
            indent: 0.0,
            text,
            segments,
            lines,
        };
    }

    let leading = baseline(&lines[0]) - baseline(&lines[1]);
    let rest = &lines[1..];
    let not_last = &lines[..lines.len() - 1];
    let left = rest.iter().map(x).fold(f64::INFINITY, f64::min);
    let max_right = lines.iter().map(right).fold(f64::NEG_INFINITY, f64::max);
    let min_x = lines.iter().map(x).fold(f64::INFINITY, f64::min);

    let lefts_aligned = rest.iter().all(|l| near(x(l), left)) && x(&lines[0]) >= left - EDGE * em;
    let rights_aligned = |ls: &[TextLine]| ls.iter().all(|l| near(right(l), max_right));
    let centers: Vec<f64> = lines.iter().map(|l| x(l) + l.width / 2.0).collect();
    let centered = centers.iter().all(|c| near(*c, centers[0]));

    // Two lines ending together, the first far in: right-aligned, not an indent.
    let far_in = x(&lines[0]) - left > 3.0 * em;
    let lefts_equal = lines.iter().all(|l| near(x(l), x(&lines[0])));
    let align = if lines.len() == 2 && far_in && rights_aligned(&lines) {
        TextAlign::Right
    } else if centered && !lefts_equal {
        TextAlign::Center
    } else if lefts_aligned && not_last.len() >= 2 && rights_aligned(not_last) {
        TextAlign::Justify
    } else if lefts_aligned {
        TextAlign::Left
    } else if centered {
        TextAlign::Center
    } else if rights_aligned(&lines) {
        TextAlign::Right
    } else {
        TextAlign::Left
    };

    let widest = lines.iter().map(|l| l.width).fold(0.0, f64::max);
    let mean_center = centers.iter().sum::<f64>() / centers.len() as f64;
    let (left, width, indent) = match align {
        TextAlign::Left | TextAlign::Justify => (left, max_right - left, x(&lines[0]) - left),
        TextAlign::Center => (mean_center - widest / 2.0, widest, 0.0),
        TextAlign::Right => (min_x, max_right - min_x, 0.0),
    };
    Paragraph {
        align,
        leading,
        left,
        width,
        indent,
        text,
        segments,
        lines,
    }
}

/// Join the lines' text and segments. A line break is a space — except after a word
/// hyphenated at the line end (`infor-` + `mation` → `information`).
fn join(lines: &[TextLine]) -> (String, Vec<Segment>) {
    let mut text = String::new();
    let mut segments: Vec<Segment> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let mut line_segments = line.segments.clone();
        if i > 0 {
            if hyphenated(&text, &line.text) {
                text.pop();
                if let Some(last) = segments.last_mut() {
                    last.text.pop();
                }
            } else {
                text.push(' ');
                if let Some(last) = segments.last_mut() {
                    last.text.push(' ');
                }
            }
        }
        text.push_str(&line.text);
        for segment in line_segments.drain(..) {
            match segments.last_mut() {
                Some(last) if last.font == segment.font && last.fill == segment.fill => {
                    last.text.push_str(&segment.text);
                }
                _ => segments.push(segment),
            }
        }
    }
    segments.retain(|s| !s.text.is_empty());
    (text, segments)
}

/// `…infor-` followed by `mation…`: a word split over two lines.
fn hyphenated(before: &str, after: &str) -> bool {
    let mut end = before.chars().rev();
    matches!(end.next(), Some('-' | '\u{AD}'))
        && end.next().is_some_and(char::is_alphabetic)
        && after.chars().next().is_some_and(char::is_lowercase)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::FillColor;

    /// A horizontal line at (x, y), size 10, `width` pt of visible text.
    fn line(x: f64, y: f64, width: f64, text: &str) -> TextLine {
        TextLine {
            text: text.into(),
            bbox: Rect {
                x,
                y: y - 2.0,
                width,
                height: 10.0,
            },
            font_size: 10.0,
            ops: vec![],
            glyphs: vec![],
            matrix: Matrix::new(10.0, 0.0, 0.0, 10.0, x, y),
            dir: (1.0, 0.0),
            width,
            segments: vec![Segment {
                text: text.into(),
                font: Some("F1".into()),
                fill: FillColor::default(),
            }],
        }
    }

    fn summary(ps: &[Paragraph]) -> Vec<(usize, TextAlign)> {
        ps.iter().map(|p| (p.lines.len(), p.align)).collect()
    }

    #[test]
    fn justified_paragraph_with_indent_then_a_new_one() {
        let ps = paragraphs(vec![
            line(90.0, 700.0, 210.0, "Indented first"),
            line(72.0, 686.0, 228.0, "full line"),
            line(72.0, 672.0, 228.0, "full line"),
            line(72.0, 658.0, 100.0, "last."),
            line(72.0, 630.0, 228.0, "next paragraph"), // bigger gap
        ]);
        assert_eq!(
            summary(&ps),
            vec![(4, TextAlign::Justify), (1, TextAlign::Left)]
        );
        let p = &ps[0];
        assert_eq!(
            (p.left, p.width, p.indent, p.leading),
            (72.0, 228.0, 18.0, 14.0)
        );
        assert_eq!(p.text, "Indented first full line full line last.");
    }

    #[test]
    fn ragged_left_centered_and_right() {
        let ps = paragraphs(vec![
            line(72.0, 700.0, 200.0, "a"),
            line(72.0, 686.0, 150.0, "b"),
            line(72.0, 672.0, 60.0, "c"),
            line(100.0, 640.0, 200.0, "centred"),
            line(130.0, 626.0, 140.0, "centred"),
            line(250.0, 600.0, 50.0, "right"),
            line(200.0, 586.0, 100.0, "right"),
        ]);
        assert_eq!(
            summary(&ps),
            vec![
                (3, TextAlign::Left),
                (2, TextAlign::Center),
                (2, TextAlign::Right)
            ]
        );
        assert_eq!((ps[1].left, ps[1].width), (100.0, 200.0));
    }

    #[test]
    fn an_indented_line_starts_a_new_paragraph() {
        let ps = paragraphs(vec![
            line(72.0, 700.0, 228.0, "a"),
            line(72.0, 686.0, 228.0, "b"),
            line(90.0, 672.0, 210.0, "new paragraph, no gap"),
            line(72.0, 658.0, 228.0, "c"),
        ]);
        assert_eq!(
            summary(&ps).iter().map(|s| s.0).collect::<Vec<_>>(),
            vec![2, 2]
        );
    }

    #[test]
    fn two_centred_lines_are_not_an_indent() {
        let ps = paragraphs(vec![
            line(90.0, 640.0, 220.0, "first, a bit shorter"),
            line(75.0, 626.0, 250.0, "second line"),
        ]);
        assert_eq!(summary(&ps), vec![(2, TextAlign::Center)]);
    }

    #[test]
    fn three_centred_lines() {
        let ps = paragraphs(vec![
            line(100.0, 640.0, 200.0, "a"),
            line(130.0, 626.0, 140.0, "b"),
            line(80.0, 612.0, 240.0, "c"),
        ]);
        assert_eq!(summary(&ps), vec![(3, TextAlign::Center)]);
    }

    #[test]
    fn different_sizes_do_not_mix() {
        let mut title = line(72.0, 720.0, 100.0, "Title");
        title.font_size = 18.0;
        let ps = paragraphs(vec![title, line(72.0, 700.0, 200.0, "body")]);
        assert_eq!(ps.len(), 2);
    }

    #[test]
    fn hyphenated_words_are_joined() {
        let ps = paragraphs(vec![
            line(72.0, 700.0, 228.0, "the infor-"),
            line(72.0, 686.0, 228.0, "mation is here, well-"),
            line(72.0, 672.0, 100.0, "Known"),
        ]);
        assert_eq!(ps[0].text, "the information is here, well- Known");
        assert_eq!(ps[0].segments[0].text, ps[0].text);
    }
}

//! Text edits: replace the text of a line.
//!
//! 1. **Remove the old glyphs** from the content stream. A glyph can't just be deleted:
//!    the pen would no longer move past it, and the rest of the line would slide left.
//!    So each removed glyph becomes a `TJ` number that moves the pen by exactly its
//!    advance — the page looks the same, minus those glyphs:
//!
//!    ```text
//!    (Hello world) Tj     →  [(Hello ) -2779.5] TJ       ("world" removed)
//!    ```
//!
//! 2. **Draw the new text** after the page content, starting where the line started, in
//!    the same direction, size and fill color:
//!    - in the line's own font, if every character already appears on the page in that
//!      font (then its glyph is surely in the embedded subset) — the usual typo fix;
//!    - otherwise in the bundled font most like it ([`Face::like`]: sans/serif, regular/
//!      bold), embedded as [`EmbeddedFont`] — one subset per face for the whole document,
//!      added to the resources of every page that needs it.
//!
//! TODO: keep `Tc`/`Tw` of the original, reflow paragraphs, embed a font for any script.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use lopdf::content::Operation;
use lopdf::{Dictionary, Object, ObjectId, StringFormat};

use crate::content::{Event, FillColor, Matrix, Op, TextItem};
use crate::extract::paragraphs::{Paragraph, paragraphs};
use crate::extract::text::lines;
use crate::fonts::{EmbeddedFont, Face, FontMap};
use crate::{Document, EditSpan, PdfError, TextAlign};

/// Width of a space, in 1/1000 em, when the original font has no space glyph to reuse.
const SPACE: f64 = 250.0;

/// `"p0-txt3"` → `Some((0, 3))` (page index, line number). See `extract::text_id`.
pub(crate) fn parse_text_id(id: &str) -> Option<(usize, usize)> {
    let (page, line) = id.strip_prefix('p')?.split_once("-txt")?;
    Some((page.parse().ok()?, line.parse().ok()?))
}

/// What text edits do to one page's content.
#[derive(Debug, Default)]
pub(crate) struct TextChanges {
    /// Show operator index → the operators that replace it.
    pub replacements: BTreeMap<usize, Vec<Operation>>,
    /// Operators drawn after the original content (filled by [`draw_new_lines`]).
    pub appended: Vec<Operation>,
    /// New text to draw, once the embedded fonts for the whole document exist.
    pub new_lines: Vec<NewLine>,
    /// Font resource names already used on the page.
    pub taken_names: BTreeSet<String>,
}

/// New text for one line: pieces in different fonts/colors, drawn one after another.
#[derive(Debug)]
pub(crate) struct NewLine {
    pub matrix: Matrix,
    pub parts: Vec<Part>,
}

#[derive(Debug)]
pub(crate) struct Part {
    pub fill: FillColor,
    pub font: PartFont,
}

#[derive(Debug)]
pub(crate) enum PartFont {
    /// The original font (resource name), with the text already in its codes.
    Original { name: String, items: Vec<TextItem> },
    /// A bundled font, embedded later for the whole document. `space_extra`: a `TJ`
    /// number put after every space (justified text).
    Embedded {
        face: Face,
        text: String,
        space_extra: f64,
    },
}

/// Plan the edits of one page (`edits`: paragraph number → new pieces of text). The
/// caller rewrites the content.
pub(crate) fn plan(
    edits: &BTreeMap<usize, Vec<EditSpan>>,
    ops: &[Op],
    events: &[Event],
    fonts: &FontMap,
) -> Result<TextChanges, PdfError> {
    let paragraphs = paragraphs(lines(events));
    let mut changes = TextChanges {
        taken_names: fonts.keys().cloned().collect(),
        ..TextChanges::default()
    };

    // 1. Which glyphs go away: op index → glyph indices.
    let mut removed: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    let mut targets: Vec<(&Paragraph, &[EditSpan])> = Vec::new();
    for (&no, spans) in edits {
        let paragraph = paragraphs
            .get(no)
            .ok_or(PdfError::InvalidEdit("unknown element id"))?;
        for &(op, glyph) in paragraph.glyphs() {
            removed.entry(op).or_default().insert(glyph);
        }
        if spans.iter().any(|span| !span.text.trim().is_empty()) {
            targets.push((paragraph, spans));
        }
    }
    for (op_index, glyphs) in &removed {
        let event = events
            .iter()
            .find(|e| matches!(e, Event::Text { op_index: i, .. } if i == op_index))
            .ok_or(PdfError::InvalidEdit("unknown element id"))?;
        changes
            .replacements
            .insert(*op_index, without_glyphs(&ops[*op_index], event, glyphs));
    }

    // 2. New text: measured, wrapped and laid out like the paragraph was.
    let used = used_codes(events);
    for (paragraph, spans) in targets {
        let glyphs = shape(paragraph, spans, fonts, &used)?;
        changes.new_lines.extend(layout(paragraph, glyphs, &used));
    }
    Ok(changes)
}

/// The font a character of new text is drawn in.
#[derive(Debug, Clone, PartialEq)]
enum GlyphFont {
    /// The original font (resource name) — it has this character on the page.
    Original(String),
    Embedded(Face),
}

/// One character of new text, with its font, color and advance on the page (pt).
#[derive(Debug, Clone)]
struct NewGlyph {
    ch: char,
    font: GlyphFont,
    fill: FillColor,
    advance: f64,
}

/// Decide the font of every character and measure it. Each piece takes its style from
/// one of the paragraph's segments; characters that segment's font has on the page stay
/// in it, the others switch (one run at a time) to the bundled font most like it.
fn shape(
    paragraph: &Paragraph,
    spans: &[EditSpan],
    fonts: &FontMap,
    used: &HashMap<&str, HashMap<char, Vec<u8>>>,
) -> Result<Vec<NewGlyph>, PdfError> {
    let m = paragraph.matrix();
    let scale = m.a.hypot(m.b); // text space → page, for font size 1
    let mut glyphs = Vec::new();
    for span in spans.iter().filter(|span| !span.text.is_empty()) {
        let segment = paragraph
            .segments
            .get(span.style)
            .ok_or(PdfError::InvalidEdit("unknown text style"))?;
        let original = segment.font.as_deref().and_then(|name| {
            let font = fonts.get(name)?;
            (!font.type3).then_some((name, font, used.get(name)?))
        });
        let face = Face::like(
            segment
                .font
                .as_deref()
                .and_then(|name| fonts.get(name))
                .and_then(|font| font.base_font.as_deref()),
        );
        for (in_original, text) in runs(&span.text, |ch| {
            original.is_some_and(|(_, _, codes)| codes.contains_key(&ch))
        }) {
            for ch in text.chars() {
                let (font, em) = match original {
                    Some((name, font, codes)) if in_original => {
                        let em = match codes.get(&ch) {
                            Some(code) => font.glyphs(code).first().map_or(0.0, |g| g.width),
                            None => SPACE / 1000.0, // a missing space: a pen move
                        };
                        (GlyphFont::Original(name.to_owned()), em)
                    }
                    _ => {
                        let em = face.advance(ch).ok_or(PdfError::UnsupportedText)?;
                        (GlyphFont::Embedded(face), em)
                    }
                };
                glyphs.push(NewGlyph {
                    ch,
                    font,
                    fill: segment.fill,
                    advance: em * scale,
                });
            }
        }
    }
    Ok(glyphs)
}

/// Break the glyphs into lines that fit the paragraph and place them like it was laid
/// out: same left edge, first-line indent, leading and alignment (justified lines get
/// their spaces widened). A one-line paragraph stays one line.
fn layout(
    paragraph: &Paragraph,
    glyphs: Vec<NewGlyph>,
    used: &HashMap<&str, HashMap<char, Vec<u8>>>,
) -> Vec<NewLine> {
    let multi = paragraph.lines.len() > 1;
    let available = |line_no: usize| {
        let indent = if line_no == 0 { paragraph.indent } else { 0.0 };
        // A little slack: the same text must wrap the same way it did.
        (paragraph.width - indent) * 1.01 + 0.5
    };

    // Greedy line breaking at spaces.
    let mut lines: Vec<Vec<NewGlyph>> = vec![Vec::new()];
    let mut width = 0.0;
    for word in words(glyphs) {
        let room = available(lines.len() - 1);
        let line = lines.last_mut().expect("never empty");
        let word_width: f64 = word.iter().map(|g| g.advance).sum();
        let ink: f64 = word
            .iter()
            .skip_while(|g| g.ch == ' ')
            .map(|g| g.advance)
            .sum();
        if !multi || line.is_empty() || width + word_width <= room {
            let word: Vec<NewGlyph> = if line.is_empty() {
                word.into_iter().skip_while(|g| g.ch == ' ').collect()
            } else {
                word
            };
            width += word.iter().map(|g| g.advance).sum::<f64>();
            line.extend(word);
        } else {
            lines.push(word.into_iter().skip_while(|g| g.ch == ' ').collect());
            width = ink;
        }
    }

    let m = paragraph.matrix();
    let scale = m.a.hypot(m.b);
    let count = lines.len();
    lines
        .into_iter()
        .enumerate()
        .map(|(i, glyphs)| {
            let line_width: f64 = glyphs.iter().map(|g| g.advance).sum();
            let indent = if i == 0 { paragraph.indent } else { 0.0 };
            let free = paragraph.width - indent - line_width;
            let x = paragraph.left
                + indent
                + match paragraph.align {
                    TextAlign::Left | TextAlign::Justify => 0.0,
                    TextAlign::Center => free / 2.0,
                    TextAlign::Right => free,
                };
            let spaces = glyphs.iter().filter(|g| g.ch == ' ').count();
            let space_extra = if paragraph.align == TextAlign::Justify
                && i + 1 < count
                && spaces > 0
                && free > 0.0
            {
                -(free / spaces as f64) / scale * 1000.0 // TJ number after each space
            } else {
                0.0
            };
            let matrix = if multi {
                Matrix {
                    e: x,
                    f: baseline_y(paragraph, i),
                    ..m
                }
            } else {
                m // one line: exactly where it was (also for rotated text)
            };
            NewLine {
                matrix,
                parts: parts(glyphs, space_extra, used),
            }
        })
        .collect()
}

/// Where line `i` of the new text goes: on the original lines' baselines (producers
/// round them, so they are not exactly `leading` apart), then on at the average leading.
fn baseline_y(paragraph: &Paragraph, i: usize) -> f64 {
    let lines = &paragraph.lines;
    match lines.get(i) {
        Some(line) => line.matrix.f,
        None => {
            let last = lines.len() - 1;
            let average = (lines[0].matrix.f - lines[last].matrix.f) / last.max(1) as f64;
            lines[last].matrix.f - (i - last) as f64 * average
        }
    }
}

/// Words with the spaces before them: `[" Hello", " world"]`.
fn words(glyphs: Vec<NewGlyph>) -> Vec<Vec<NewGlyph>> {
    let mut words: Vec<Vec<NewGlyph>> = Vec::new();
    for glyph in glyphs {
        let starts_word = glyph.ch == ' '
            && words
                .last()
                .and_then(|w| w.last())
                .is_none_or(|last| last.ch != ' ');
        match words.last_mut() {
            Some(word) if !starts_word => word.push(glyph),
            _ => words.push(vec![glyph]),
        }
    }
    words
}

/// Group a line's glyphs into parts of one font and color, ready to draw.
fn parts(
    glyphs: Vec<NewGlyph>,
    space_extra: f64,
    used: &HashMap<&str, HashMap<char, Vec<u8>>>,
) -> Vec<Part> {
    let mut runs: Vec<(GlyphFont, FillColor, String)> = Vec::new();
    for g in glyphs {
        match runs.last_mut() {
            Some((font, fill, text)) if *font == g.font && *fill == g.fill => text.push(g.ch),
            _ => runs.push((g.font, g.fill, g.ch.to_string())),
        }
    }
    runs.into_iter()
        .map(|(font, fill, text)| Part {
            fill,
            font: match font {
                GlyphFont::Original(name) => {
                    let codes = used.get(name.as_str()).cloned().unwrap_or_default();
                    PartFont::Original {
                        items: encode_with(&codes, &text, space_extra).unwrap_or_default(),
                        name,
                    }
                }
                GlyphFont::Embedded(face) => PartFont::Embedded {
                    face,
                    text,
                    space_extra,
                },
            },
        })
        .collect()
}

/// Draw the page's new lines; embedded fonts come from `fonts` (face → subset and its
/// object id) and are added to the page's resources as needed.
pub(crate) fn draw_new_lines(
    doc: &Document,
    out: &mut lopdf::Document,
    page: usize,
    changes: &mut TextChanges,
    fonts: &BTreeMap<Face, (EmbeddedFont, ObjectId)>,
) -> Result<(), PdfError> {
    let mut names: BTreeMap<Face, String> = BTreeMap::new();
    for line in std::mem::take(&mut changes.new_lines) {
        let mut parts = Vec::new();
        for part in line.parts {
            let (name, items) = match part.font {
                PartFont::Original { name, items } => (name, items),
                PartFont::Embedded {
                    face,
                    text,
                    space_extra,
                } => {
                    let (font, font_id) = fonts
                        .get(&face)
                        .ok_or(PdfError::Write("embedded font missing".into()))?;
                    let name = match names.get(&face) {
                        Some(name) => name.clone(),
                        None => {
                            let name = free_font_name(&changes.taken_names, face.name());
                            add_font_resource(doc, out, page, &name, *font_id)?;
                            changes.taken_names.insert(name.clone());
                            names.insert(face, name.clone());
                            name
                        }
                    };
                    let mut items = TjBuilder::default();
                    for ch in text.chars() {
                        items.text(&font.encode(ch.encode_utf8(&mut [0; 4])));
                        if ch == ' ' {
                            items.number(space_extra);
                        }
                    }
                    (name, items.0)
                }
            };
            parts.push((part.fill, name, items));
        }
        draw(&mut changes.appended, line.matrix, parts);
    }
    Ok(())
}

/// The show operator `op` (drawn as `event`) without the glyphs in `removed` — same pen
/// movement, so everything after it stays where it was.
fn without_glyphs(op: &Op, event: &Event, removed: &BTreeSet<usize>) -> Vec<Operation> {
    let Event::Text {
        glyphs,
        font_size,
        horizontal_scaling,
        ..
    } = event
    else {
        return Vec::new();
    };
    let (prefix, items): (Vec<Operation>, Vec<TextItem>) = match op {
        Op::ShowText(bytes) => (vec![], vec![TextItem::Text(bytes.clone())]),
        Op::ShowTextArray(items) => (vec![], items.clone()),
        Op::NextLineShowText(bytes) => {
            (vec![op_("T*", vec![])], vec![TextItem::Text(bytes.clone())])
        }
        Op::NextLineShowTextSpaced {
            word_spacing,
            char_spacing,
            text,
        } => (
            vec![
                op_("Tw", vec![Object::Real(*word_spacing)]),
                op_("Tc", vec![Object::Real(*char_spacing)]),
                op_("T*", vec![]),
            ],
            vec![TextItem::Text(text.clone())],
        ),
        _ => return Vec::new(),
    };

    // A TJ number n moves the pen by −n/1000 · size · scaling.
    let scale = font_size * horizontal_scaling;
    let mut out = TjBuilder::default();
    let mut next = 0; // index of the next glyph
    for item in items {
        match item {
            TextItem::Adjust(n) => out.number(n),
            TextItem::Text(bytes) => {
                let mut consumed = 0;
                while consumed < bytes.len() {
                    let Some(glyph) = glyphs.get(next) else { break };
                    consumed += glyph.code.len().max(1);
                    if removed.contains(&next) {
                        if scale.abs() > 1e-9 {
                            out.number(-glyph.advance * 1000.0 / scale);
                        }
                    } else {
                        out.text(&glyph.code);
                    }
                    next += 1;
                }
            }
        }
    }
    let mut ops = prefix;
    ops.push(out.operation());
    ops
}

/// Builds a `TJ` array, merging neighbouring strings and numbers.
#[derive(Default)]
struct TjBuilder(Vec<TextItem>);

impl TjBuilder {
    fn text(&mut self, code: &[u8]) {
        match self.0.last_mut() {
            Some(TextItem::Text(bytes)) => bytes.extend_from_slice(code),
            _ => self.0.push(TextItem::Text(code.to_vec())),
        }
    }

    fn number(&mut self, n: f64) {
        match self.0.last_mut() {
            Some(TextItem::Adjust(m)) => *m += n,
            _ => self.0.push(TextItem::Adjust(n)),
        }
    }

    fn operation(self) -> Operation {
        tj(self.0)
    }
}

fn tj(items: Vec<TextItem>) -> Operation {
    let array = items
        .into_iter()
        .filter(|item| !matches!(item, TextItem::Adjust(n) if n.abs() < 1e-6))
        .map(|item| match item {
            TextItem::Text(bytes) => Object::String(bytes, StringFormat::Hexadecimal),
            TextItem::Adjust(n) => Object::Real(n),
        })
        .collect();
    op_("TJ", vec![Object::Array(array)])
}

fn op_(operator: &str, operands: Vec<Object>) -> Operation {
    Operation::new(operator, operands)
}

/// Cut `text` into runs of characters that `available` says yes / no to. Spaces don't
/// decide: they join the run they are in (a missing space can be drawn as a pen move).
fn runs(text: &str, available: impl Fn(char) -> bool) -> Vec<(bool, String)> {
    let mut runs: Vec<(bool, String)> = Vec::new();
    for ch in text.chars() {
        let here = match runs.last() {
            Some((current, _)) if ch == ' ' => *current,
            _ => available(ch),
        };
        match runs.last_mut() {
            Some((current, run)) if *current == here => run.push(ch),
            _ => runs.push((here, ch.to_string())),
        }
    }
    runs
}

/// Font name → (character → code) for every single-character glyph on the page.
fn used_codes(events: &[Event]) -> HashMap<&str, HashMap<char, Vec<u8>>> {
    let mut used: HashMap<&str, HashMap<char, Vec<u8>>> = HashMap::new();
    for event in events {
        if let Event::Text {
            font: Some(font),
            glyphs,
            ..
        } = event
        {
            let codes = used.entry(font.as_str()).or_default();
            for glyph in glyphs {
                let mut chars = glyph.text.chars();
                if let (Some(ch), None) = (chars.next(), chars.next())
                    && ch != char::REPLACEMENT_CHARACTER
                {
                    codes.entry(ch).or_insert_with(|| glyph.code.clone());
                }
            }
        }
    }
    used
}

/// `text` in a font's codes, or `None` if a character isn't available. A missing space
/// becomes a pen move instead.
fn encode_with(
    codes: &HashMap<char, Vec<u8>>,
    text: &str,
    space_extra: f64,
) -> Option<Vec<TextItem>> {
    let mut out = TjBuilder::default();
    for ch in text.chars() {
        match codes.get(&ch) {
            Some(code) => out.text(code),
            None if ch == ' ' => out.number(-SPACE),
            None => return None,
        }
        if ch == ' ' {
            out.number(space_extra);
        }
    }
    Some(out.0)
}

/// `q BT <line matrix> Tm  <color> /font 1 Tf [...] TJ  <color> /font 1 Tf [...] TJ … ET Q`
/// — the line matrix already holds the size, direction and position, so the font size is 1.
fn draw(out: &mut Vec<Operation>, matrix: Matrix, parts: Vec<(FillColor, String, Vec<TextItem>)>) {
    out.push(op_("q", vec![]));
    out.push(op_("BT", vec![]));
    out.push(op_("Tm", matrix.to_operands()));
    // One text object: each piece starts where the previous one ended.
    for (fill, font, items) in parts {
        match fill {
            FillColor::Gray(g) => out.push(op_("g", vec![Object::Real(g)])),
            FillColor::Rgb(c) => out.push(op_("rg", c.map(Object::Real).to_vec())),
            FillColor::Cmyk(c) => out.push(op_("k", c.map(Object::Real).to_vec())),
            FillColor::Other => out.push(op_("g", vec![Object::Integer(0)])), // untracked: black
        }
        out.push(op_(
            "Tf",
            vec![Object::Name(font.into_bytes()), Object::Integer(1)],
        ));
        out.push(tj(items));
    }
    out.push(op_("ET", vec![]));
    out.push(op_("Q", vec![]));
}

/// `base`, or `base1`, `base2`… — a font resource name not used on the page yet.
fn free_font_name(taken: &BTreeSet<String>, base: &str) -> String {
    (0..)
        .map(|n| match n {
            0 => base.to_string(),
            n => format!("{base}{n}"),
        })
        .find(|name| !taken.contains(name))
        .expect("an unused name exists")
}

/// Put `/name font_id` into the page's `/Font` resources. The page gets its own copy of
/// the resource dictionaries, so pages sharing them are not affected.
fn add_font_resource(
    doc: &Document,
    out: &mut lopdf::Document,
    page: usize,
    name: &str,
    font_id: ObjectId,
) -> Result<(), PdfError> {
    let page_id = doc.page_id(page)?;
    let write_err = |e: lopdf::Error| PdfError::Write(e.to_string());

    // The resources in effect: the page's own, else the nearest inherited ones.
    let mut resources: Dictionary = doc
        .page_resources(page)?
        .first()
        .map(|d| (*d).clone())
        .unwrap_or_default();
    let mut font_dict = match resources.get(b"Font") {
        Ok(Object::Reference(id)) => out.get_dictionary(*id).map_err(write_err)?.clone(),
        Ok(Object::Dictionary(d)) => d.clone(),
        _ => Dictionary::new(),
    };
    font_dict.set(name, Object::Reference(font_id));
    resources.set("Font", Object::Dictionary(font_dict));

    out.get_dictionary_mut(page_id)
        .map_err(write_err)?
        .set("Resources", Object::Dictionary(resources));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ShownGlyph;

    #[test]
    fn parses_text_ids() {
        assert_eq!(parse_text_id("p0-txt0"), Some((0, 0)));
        assert_eq!(parse_text_id("p3-txt12"), Some((3, 12)));
        assert_eq!(parse_text_id("p0-img0"), None);
        assert_eq!(parse_text_id("p0-txt"), None);
        assert_eq!(parse_text_id("x0-txt1"), None);
    }

    /// `Hello` at size 10, each glyph 5 pt wide (0.5 em), Tz 50 → each glyph moves 2.5.
    fn hello(op_index: usize) -> Event {
        let glyphs = "Hello"
            .bytes()
            .enumerate()
            .map(|(i, b)| ShownGlyph {
                text: (b as char).to_string(),
                code: vec![b],
                origin: (2.5 * i as f64, 0.0),
                end: (2.5 * (i + 1) as f64, 0.0),
                advance: 2.5,
            })
            .collect();
        Event::Text {
            font: Some("F1".into()),
            matrix: Matrix::new(5.0, 0.0, 0.0, 10.0, 0.0, 0.0),
            end: Matrix::new(5.0, 0.0, 0.0, 10.0, 12.5, 0.0),
            text: "Hello".into(),
            bytes: b"Hello".to_vec(),
            glyphs,
            font_size: 10.0,
            horizontal_scaling: 0.5,
            fill: FillColor::default(),
            ascent: 800.0,
            descent: -200.0,
            op_index,
        }
    }

    fn array(op: &Operation) -> Vec<Object> {
        assert_eq!(op.operator, "TJ");
        op.operands[0].as_array().unwrap().clone()
    }

    #[test]
    fn removed_glyphs_become_pen_moves() {
        let ops = without_glyphs(
            &Op::ShowText(b"Hello".to_vec()),
            &hello(0),
            &BTreeSet::from([1, 2]),
        );
        // e, l removed: 2 × 2.5 pt = 5 pt = −n/1000 · 10 · 0.5  →  n = −1000
        assert_eq!(
            array(&ops[0]),
            vec![
                Object::String(b"H".to_vec(), StringFormat::Hexadecimal),
                Object::Real(-1000.0),
                Object::String(b"lo".to_vec(), StringFormat::Hexadecimal),
            ]
        );
    }

    #[test]
    fn existing_tj_numbers_are_kept_and_merged() {
        let op = Op::ShowTextArray(vec![
            TextItem::Text(b"He".to_vec()),
            TextItem::Adjust(120.0),
            TextItem::Text(b"llo".to_vec()),
        ]);
        let ops = without_glyphs(&op, &hello(0), &BTreeSet::from([1, 2, 3, 4]));
        assert_eq!(
            array(&ops[0]),
            vec![
                Object::String(b"H".to_vec(), StringFormat::Hexadecimal),
                Object::Real(-500.0 + 120.0 - 1500.0),
            ]
        );
    }

    #[test]
    fn quote_operators_keep_their_line_move() {
        let op = Op::NextLineShowTextSpaced {
            word_spacing: 2.0,
            char_spacing: 1.0,
            text: b"Hello".to_vec(),
        };
        let ops = without_glyphs(&op, &hello(0), &BTreeSet::from([0, 1, 2, 3, 4]));
        let names: Vec<&str> = ops.iter().map(|o| o.operator.as_str()).collect();
        assert_eq!(names, vec!["Tw", "Tc", "T*", "TJ"]);
    }

    #[test]
    fn reuses_codes_seen_on_the_page() {
        let events = [hello(0)];
        let used = used_codes(&events);
        let codes = &used["F1"];
        assert_eq!(
            encode_with(codes, "hole", 0.0),
            None,
            "no 'h' on the page — only 'H'"
        );
        let items = encode_with(codes, "Hell o", 0.0).unwrap();
        assert_eq!(
            items,
            vec![
                TextItem::Text(b"Hell".to_vec()),
                TextItem::Adjust(-SPACE),
                TextItem::Text(b"o".to_vec()),
            ]
        );
    }

    #[test]
    fn cuts_text_into_runs_the_font_has_and_hasnt() {
        let has = |ch: char| "Helo".contains(ch);
        let got = runs("Hello wOrld", has);
        let want = [(true, "Hello "), (false, "wOr"), (true, "l"), (false, "d")];
        assert_eq!(got, want.map(|(b, s)| (b, s.to_string())).to_vec());
    }

    #[test]
    fn picks_a_free_font_name() {
        let mut taken = BTreeSet::new();
        assert_eq!(free_font_name(&taken, "PalimSans"), "PalimSans");
        taken.insert("PalimSans".to_string());
        assert_eq!(free_font_name(&taken, "PalimSans"), "PalimSans1");
    }
}

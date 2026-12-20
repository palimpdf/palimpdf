//! Fonts — turn glyph codes into text and measure them.
//!
//! The bytes in `(Hello) Tj` are *codes*, not text. What a code means depends on the font:
//!
//! | font                         | code length | code → text                               | widths            |
//! |------------------------------|-------------|-------------------------------------------|-------------------|
//! | simple (Type1, TrueType, Type3) | 1 byte   | `/ToUnicode`, else `/Encoding` + `/Differences` | `/Widths`, else standard 14 metrics |
//! | composite (Type0 + CIDFont)  | 2 bytes¹    | `/ToUnicode` (nothing else is reliable)   | `/W` + `/DW`      |
//!
//! ¹ `Identity-H`/`-V`, which is what Chrome, Word, LibreOffice… write.
//!
//! Never fails: a broken or unknown font degrades to [`Font::fallback`] (U+FFFD for codes
//! we can't decode, width 500), because one bad font must not hide the rest of the page.
//!
//! TODO: predefined CJK CMaps / embedded encoding CMaps (variable code lengths),
//! vertical writing, Symbol/ZapfDingbats built-in encodings, embedding fonts for new text.

pub mod cmap;
mod embedded;
mod encoding;
mod tables;
mod widths;

use std::collections::HashMap;

use lopdf::{Dictionary, Object};

pub use cmap::ToUnicode;
pub(crate) use embedded::{EmbeddedFont, Face};
use encoding::SimpleEncoding;
use widths::{FALLBACK_WIDTH, SimpleWidths, Widths, parse_cid_widths};

use crate::{Document, PdfError};

/// Fonts of one page by resource name (`/F1` → `"F1"`).
pub type FontMap = HashMap<String, Font>;

/// Biggest `/ToUnicode` stream we decode (bomb-safe).
const MAX_CMAP_BYTES: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Font {
    kind: Kind,
    to_unicode: Option<ToUnicode>,
    widths: Widths,
    /// Glyph-space → text-space factor for widths: 1/1000, except Type3 (`/FontMatrix`).
    width_scale: f64,
    /// Above / below the baseline, in 1/1000 em (descent is negative).
    pub ascent: f64,
    pub descent: f64,
    /// Type3 glyphs are little drawings in their own coordinate system (`/FontMatrix`).
    pub type3: bool,
    /// `/BaseFont` without the subset tag (`ABCDEF+Arial-BoldMT` → `Arial-BoldMT`).
    pub base_font: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Simple(SimpleEncoding),
    Composite,
}

/// One glyph of shown text.
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    pub code: u32,
    /// Bytes this code took (1 for simple fonts, 2 for Identity-H).
    pub len: usize,
    /// What the glyph means; U+FFFD if the font doesn't say.
    pub text: String,
    /// Advance width in text space for font size 1 (i.e. already divided by 1000).
    pub width: f64,
}

impl Glyph {
    /// Word spacing (`Tw`) applies only to the single-byte code 32 (ISO 32000-1, §9.3.3).
    pub fn is_word_space(&self) -> bool {
        self.len == 1 && self.code == 32
    }
}

impl Font {
    /// What we use when a font is missing or unknown: WinAnsi codes, width 500.
    pub fn fallback() -> Font {
        Font {
            kind: Kind::Simple(SimpleEncoding::win_ansi()),
            to_unicode: None,
            widths: Widths::Fixed(FALLBACK_WIDTH),
            width_scale: 0.001,
            ascent: 750.0,
            descent: -250.0,
            type3: false,
            base_font: None,
        }
    }

    /// Split shown bytes into glyphs.
    pub fn glyphs(&self, bytes: &[u8]) -> Vec<Glyph> {
        let len = match self.kind {
            Kind::Simple(_) => 1,
            Kind::Composite => 2,
        };
        bytes
            .chunks(len)
            .map(|chunk| {
                let code = cmap::code(chunk);
                let encoded = match &self.kind {
                    Kind::Simple(enc) => enc.get(code as u8),
                    Kind::Composite => None,
                };
                let text = self
                    .to_unicode
                    .as_ref()
                    .and_then(|cmap| cmap.get(chunk.len(), code))
                    .map(str::to_owned)
                    .or_else(|| encoded.map(String::from))
                    .unwrap_or_else(|| char::REPLACEMENT_CHARACTER.to_string());
                let ch = encoded.or_else(|| text.chars().next());
                Glyph {
                    code,
                    len: chunk.len(),
                    width: self.widths.get(code, ch) * self.width_scale,
                    text,
                }
            })
            .collect()
    }

    /// Shown bytes → text.
    pub fn decode(&self, bytes: &[u8]) -> String {
        self.glyphs(bytes).into_iter().map(|g| g.text).collect()
    }

    /// Build a font from its dictionary. Never fails (see module docs).
    pub fn load(doc: &Document, dict: &Dictionary) -> Font {
        let to_unicode = match get(doc, dict, b"ToUnicode") {
            Some(Object::Stream(s)) => s
                .get_plain_content_with_limit(MAX_CMAP_BYTES)
                .ok()
                .map(|data| ToUnicode::parse(&data)),
            _ => None,
        };

        if name(doc, dict, b"Subtype").as_deref() == Some(b"Type0") {
            let cid_font = match get(doc, dict, b"DescendantFonts") {
                Some(Object::Array(fonts)) => fonts.first().and_then(|o| doc.resolve(o)),
                _ => None,
            }
            .and_then(|o| o.as_dict().ok());
            let (widths, ascent, descent) = match cid_font {
                Some(cid) => {
                    let w = match get(doc, cid, b"W") {
                        Some(Object::Array(w)) => parse_cid_widths(w, |o| num(doc, o)),
                        _ => HashMap::new(),
                    };
                    let default = get(doc, cid, b"DW")
                        .and_then(|o| num(doc, o))
                        .unwrap_or(1000.0);
                    let (a, d) = descriptor_metrics(doc, cid);
                    (Widths::Cid { widths: w, default }, a, d)
                }
                None => (Widths::Fixed(1000.0), None, None),
            };
            return Font {
                kind: Kind::Composite,
                to_unicode,
                widths,
                width_scale: 0.001,
                ascent: ascent.unwrap_or(880.0),
                descent: descent.unwrap_or(-120.0),
                type3: false,
                base_font: name(doc, dict, b"BaseFont")
                    .map(|n| without_subset_tag(&String::from_utf8_lossy(&n)).to_owned()),
            };
        }

        // Simple font.
        let base_font =
            name(doc, dict, b"BaseFont").map(|n| String::from_utf8_lossy(&n).into_owned());
        let standard = base_font.as_deref().and_then(standard_font);

        let mut enc = match get(doc, dict, b"Encoding") {
            Some(Object::Name(n)) => SimpleEncoding::named(n),
            Some(Object::Dictionary(d)) => {
                name(doc, d, b"BaseEncoding").and_then(|n| SimpleEncoding::named(&n))
            }
            _ => None,
        }
        // No (known) base encoding: the font's built-in one. For non-embedded Latin
        // fonts that is StandardEncoding; embedded fonts usually come with /ToUnicode.
        .unwrap_or_else(SimpleEncoding::standard);
        if let Some(Object::Dictionary(d)) = get(doc, dict, b"Encoding")
            && let Some(Object::Array(diffs)) = get(doc, d, b"Differences")
        {
            enc.apply_differences(diffs);
        }

        let (d_ascent, d_descent) = descriptor_metrics(doc, dict);
        let missing = get(doc, dict, b"FontDescriptor")
            .and_then(|o| o.as_dict().ok())
            .and_then(|fd| get(doc, fd, b"MissingWidth"))
            .and_then(|o| num(doc, o))
            .unwrap_or(0.0);
        let widths = match get(doc, dict, b"Widths") {
            Some(Object::Array(w)) => Widths::Simple(SimpleWidths {
                first_char: get(doc, dict, b"FirstChar")
                    .and_then(|o| num(doc, o))
                    .unwrap_or(0.0)
                    .max(0.0) as u32,
                widths: w.iter().map(|o| num(doc, o).unwrap_or(missing)).collect(),
                missing,
            }),
            _ => match standard {
                Some(Standard::Metrics(m)) => Widths::Standard(m),
                Some(Standard::Courier) => Widths::Fixed(600.0),
                None => Widths::Fixed(FALLBACK_WIDTH),
            },
        };

        // Type3 glyphs live in their own space: widths go through /FontMatrix.
        let type3 = name(doc, dict, b"Subtype").as_deref() == Some(b"Type3");
        let width_scale = match (
            name(doc, dict, b"Subtype").as_deref(),
            get(doc, dict, b"FontMatrix"),
        ) {
            (Some(b"Type3"), Some(Object::Array(m))) => {
                m.first().and_then(|o| num(doc, o)).unwrap_or(0.001)
            }
            _ => 0.001,
        };

        let (s_ascent, s_descent) = match standard {
            Some(Standard::Metrics(m)) => (Some(m.ascent), Some(m.descent)),
            Some(Standard::Courier) => (Some(627.0), Some(-194.0)),
            None => (None, None),
        };
        Font {
            kind: Kind::Simple(enc),
            to_unicode,
            widths,
            width_scale,
            ascent: d_ascent.or(s_ascent).unwrap_or(750.0),
            descent: d_descent.or(s_descent).unwrap_or(-250.0),
            type3,
            base_font: base_font
                .as_deref()
                .map(|n| without_subset_tag(n).to_owned()),
        }
    }
}

/// `d[key]`, following a reference.
fn get<'a>(doc: &'a Document, d: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
    d.get(key).ok().and_then(|o| doc.resolve(o))
}

fn num(doc: &Document, o: &Object) -> Option<f64> {
    doc.resolve(o).and_then(|o| o.as_float_f64().ok())
}

fn name(doc: &Document, d: &Dictionary, key: &[u8]) -> Option<Vec<u8>> {
    match get(doc, d, key) {
        Some(Object::Name(n)) => Some(n.clone()),
        _ => None,
    }
}

/// `/Ascent` and `/Descent` of a font's `/FontDescriptor`, if they look sane.
fn descriptor_metrics(doc: &Document, font: &Dictionary) -> (Option<f64>, Option<f64>) {
    let fd = get(doc, font, b"FontDescriptor").and_then(|o| o.as_dict().ok());
    let read = |key: &[u8]| {
        fd.and_then(|fd| get(doc, fd, key))
            .and_then(|o| num(doc, o))
    };
    (
        read(b"Ascent").filter(|a| *a > 0.0),
        read(b"Descent").filter(|d| *d < 0.0),
    )
}

enum Standard {
    Metrics(&'static tables::StandardMetrics),
    Courier,
}

/// `ABCDEF+Arial` → `Arial`: a subset prefix is six capital letters and a plus.
fn without_subset_tag(base_font: &str) -> &str {
    match base_font.split_once('+') {
        Some((tag, rest)) if tag.len() == 6 && tag.bytes().all(|b| b.is_ascii_uppercase()) => rest,
        _ => base_font,
    }
}

/// Recognise a standard font (or a common alias) by its `/BaseFont`:
/// `Helvetica-Bold`, `ABCDEF+Arial,Bold`, `TimesNewRomanPS-ItalicMT`, `CourierNew` …
fn standard_font(base_font: &str) -> Option<Standard> {
    let name = without_subset_tag(base_font);
    let bold = name.contains("Bold");
    let italic = name.contains("Italic") || name.contains("Oblique");
    if name.starts_with("Courier") {
        return Some(Standard::Courier);
    }
    let m = if name.starts_with("Helvetica") || name.starts_with("Arial") {
        if bold {
            &tables::HELVETICA_BOLD
        } else {
            &tables::HELVETICA
        }
    } else if name.starts_with("Times") {
        match (bold, italic) {
            (false, false) => &tables::TIMES_ROMAN,
            (true, false) => &tables::TIMES_BOLD,
            (false, true) => &tables::TIMES_ITALIC,
            (true, true) => &tables::TIMES_BOLDITALIC,
        }
    } else {
        return None;
    };
    Some(Standard::Metrics(m))
}

/// All fonts a page can use, by resource name. Inherited resources count; the nearest
/// definition wins.
pub fn page_fonts(doc: &Document, page: usize) -> Result<FontMap, PdfError> {
    let mut fonts = FontMap::new();
    for resources in doc.page_resources(page)? {
        let Some(dict) = resources
            .get(b"Font")
            .ok()
            .and_then(|o| doc.resolve(o))
            .and_then(|o| o.as_dict().ok())
        else {
            continue;
        };
        for (name, font) in dict.iter() {
            let name = String::from_utf8_lossy(name).into_owned();
            if fonts.contains_key(&name) {
                continue;
            }
            let font = match doc.resolve(font).and_then(|o| o.as_dict().ok()) {
                Some(d) => Font::load(doc, d),
                None => Font::fallback(),
            };
            fonts.insert(name, font);
        }
    }
    Ok(fonts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_decodes_win_ansi() {
        let font = Font::fallback();
        // Windows-1252, not Windows-1250: Polish letters need /Differences or /ToUnicode.
        assert_eq!(font.decode(b"Za\xbf\xf3\xb3\xe6\x80"), "Za¿ó³æ€");
        let g = &font.glyphs(b" ")[0];
        assert!(g.is_word_space());
        assert_eq!(g.width, 0.5);
    }

    #[test]
    fn standard_font_names() {
        assert!(
            matches!(standard_font("Helvetica"), Some(Standard::Metrics(m)) if std::ptr::eq(m, &tables::HELVETICA))
        );
        assert!(
            matches!(standard_font("ABCDEF+Arial,Bold"), Some(Standard::Metrics(m)) if std::ptr::eq(m, &tables::HELVETICA_BOLD))
        );
        assert!(
            matches!(standard_font("TimesNewRomanPS-BoldItalicMT"), Some(Standard::Metrics(m)) if std::ptr::eq(m, &tables::TIMES_BOLDITALIC))
        );
        assert!(matches!(
            standard_font("CourierNewPSMT"),
            Some(Standard::Courier)
        ));
        assert!(standard_font("DejaVuSans").is_none());
    }
}

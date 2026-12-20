//! The fonts for new text when the original font can't be used: **Palim Sans** and
//! **Palim Serif**, regular and bold (Liberation Sans / Serif — look like Arial / Times —
//! cut down to Latin, Greek and Cyrillic; see `scripts/gen_fallback_font.py` and
//! `assets/fonts/OFL.txt`). [`Face::like`] picks the one closest to the original font.
//!
//! Why embed instead of naming Helvetica? The standard 14 fonts only promise Western
//! European letters. Chrome's PDF viewer, for one, draws nothing for ą ę ś ż in a
//! non-embedded Helvetica. An embedded font looks the same in every viewer.
//!
//! Only the glyphs actually used go into the PDF (a subset, a few KB), written as a
//! composite font — the same structure Chrome and Word write:
//!
//! ```text
//! Type0 /Identity-H  ── codes are 2-byte glyph ids of the subset
//!  ├─ /ToUnicode     ── glyph id → text, so the text can be copied and searched
//!  └─ CIDFontType2   ── /W widths
//!      └─ FontDescriptor ── /FontFile2 (the subset TrueType font)
//! ```

use std::collections::BTreeMap;
use std::fmt::Write as _;

use lopdf::{Dictionary, Object, ObjectId, Stream, StringFormat};
use subsetter::GlyphRemapper;
use ttf_parser::{Face as Face_, GlyphId};

use crate::PdfError;

/// One of the bundled fonts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Face {
    Sans,
    SansBold,
    Serif,
    SerifBold,
}

impl Face {
    #[cfg(test)]
    pub const ALL: [Face; 4] = [Face::Sans, Face::SansBold, Face::Serif, Face::SerifBold];

    /// The bundled font closest to a PDF font, judged by its name (`Arial-BoldMT`,
    /// `TimesNewRomanPSMT`, `DejaVuSerif-Bold`…). Same rules as the editor's `cssFont`.
    pub fn like(base_font: Option<&str>) -> Face {
        let name = base_font.unwrap_or_default().to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
        let mono = has(&["courier", "mono", "consol", "menlo"]);
        let serif = !mono
            && !name.contains("sans")
            && has(&[
                "times", "serif", "georgia", "garamond", "cambria", "roman", "minion", "palatino",
                "book",
            ]);
        let bold = has(&["bold", "black", "heavy", "semibold", "demi"]);
        match (serif, bold) {
            (false, false) => Face::Sans,
            (false, true) => Face::SansBold,
            (true, false) => Face::Serif,
            (true, true) => Face::SerifBold,
        }
    }

    fn data(self) -> &'static [u8] {
        match self {
            Face::Sans => include_bytes!("../../assets/fonts/PalimSans-Regular.ttf"),
            Face::SansBold => include_bytes!("../../assets/fonts/PalimSans-Bold.ttf"),
            Face::Serif => include_bytes!("../../assets/fonts/PalimSerif-Regular.ttf"),
            Face::SerifBold => include_bytes!("../../assets/fonts/PalimSerif-Bold.ttf"),
        }
    }

    /// PostScript name; also the resource name we give it on a page.
    pub fn name(self) -> &'static str {
        match self {
            Face::Sans => "PalimSans",
            Face::SansBold => "PalimSans-Bold",
            Face::Serif => "PalimSerif",
            Face::SerifBold => "PalimSerif-Bold",
        }
    }

    fn parse(self) -> Face_<'static> {
        Face_::parse(self.data(), 0).expect("the bundled fonts are valid (tested)")
    }

    /// Advance width of `ch` in em (`None`: the font has no glyph for it).
    pub fn advance(self, ch: char) -> Option<f64> {
        let face = self.parse();
        let gid = face.glyph_index(ch)?;
        Some(f64::from(face.glyph_hor_advance(gid)?) / f64::from(face.units_per_em()))
    }

    /// Flags for the font descriptor: non-symbolic, plus serif.
    fn flags(self) -> i64 {
        match self {
            Face::Sans | Face::SansBold => 32,
            Face::Serif | Face::SerifBold => 32 | 2,
        }
    }
}

/// A subset of one bundled font that can show some texts.
pub(crate) struct EmbeddedFont {
    face: Face,
    remapper: GlyphRemapper,
    /// New glyph id → the character it shows.
    chars: BTreeMap<u16, char>,
}

impl EmbeddedFont {
    /// A subset with every character of `texts`. `Err(ch)`: the font has no glyph for `ch`.
    pub fn for_texts<'a>(
        face_: Face,
        texts: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, char> {
        let face = face_.parse();
        let mut remapper = GlyphRemapper::new();
        let mut chars = BTreeMap::new();
        for ch in texts.into_iter().flat_map(str::chars) {
            let gid = face.glyph_index(ch).ok_or(ch)?;
            chars.insert(remapper.remap(gid.0), ch);
        }
        Ok(EmbeddedFont {
            face: face_,
            remapper,
            chars,
        })
    }

    /// Codes (2-byte glyph ids of the subset) for `text`, which must have been passed to
    /// [`Self::for_texts`].
    pub fn encode(&self, text: &str) -> Vec<u8> {
        let face = self.face.parse();
        text.chars()
            .filter_map(|ch| face.glyph_index(ch))
            .filter_map(|gid| self.remapper.get(gid.0))
            .flat_map(u16::to_be_bytes)
            .collect()
    }

    /// Write the font objects into `out`; returns the id of the font dictionary to put
    /// in a page's `/Font` resources.
    pub fn write(&self, out: &mut lopdf::Document) -> Result<ObjectId, PdfError> {
        let face = self.face.parse();
        let units = f64::from(face.units_per_em());
        let scale = |v: f64| (v * 1000.0 / units).round();
        let base_font = format!("{}+{}", self.subset_tag(), self.face.name());

        let subset = subsetter::subset(self.face.data(), 0, &self.remapper)
            .map_err(|e| PdfError::Write(format!("font subset: {e}")))?;
        let mut font_file = Stream::new(
            Dictionary::from_iter([("Length1", Object::Integer(subset.len() as i64))]),
            subset,
        );
        let _ = font_file.compress(); // stays uncompressed if that fails — still valid
        let font_file = out.add_object(font_file);

        let bbox = face.global_bounding_box();
        let descriptor = out.add_object(Dictionary::from_iter([
            ("Type", name("FontDescriptor")),
            ("FontName", name(&base_font)),
            ("Flags", Object::Integer(self.face.flags())),
            (
                "FontBBox",
                Object::Array(
                    [bbox.x_min, bbox.y_min, bbox.x_max, bbox.y_max]
                        .map(|v| Object::Real(scale(f64::from(v))))
                        .to_vec(),
                ),
            ),
            ("ItalicAngle", Object::Integer(0)),
            ("Ascent", Object::Real(scale(f64::from(face.ascender())))),
            ("Descent", Object::Real(scale(f64::from(face.descender())))),
            (
                "CapHeight",
                Object::Real(scale(f64::from(
                    face.capital_height().unwrap_or(face.ascender()),
                ))),
            ),
            ("StemV", Object::Integer(80)),
            ("FontFile2", Object::Reference(font_file)),
        ]));

        // /W [gid [width] gid [width] …] — one entry per used glyph.
        let mut widths = Vec::new();
        for old in self.remapper.remapped_gids() {
            let new = self.remapper.get(old).unwrap_or_default();
            let advance = face.glyph_hor_advance(GlyphId(old)).unwrap_or(0);
            widths.push(Object::Integer(new.into()));
            widths.push(Object::Array(vec![Object::Real(scale(f64::from(advance)))]));
        }
        let cid_font = out.add_object(Dictionary::from_iter([
            ("Type", name("Font")),
            ("Subtype", name("CIDFontType2")),
            ("BaseFont", name(&base_font)),
            (
                "CIDSystemInfo",
                Object::Dictionary(Dictionary::from_iter([
                    (
                        "Registry",
                        Object::String(b"Adobe".to_vec(), StringFormat::Literal),
                    ),
                    (
                        "Ordering",
                        Object::String(b"Identity".to_vec(), StringFormat::Literal),
                    ),
                    ("Supplement", Object::Integer(0)),
                ])),
            ),
            ("FontDescriptor", Object::Reference(descriptor)),
            ("DW", Object::Integer(1000)),
            ("W", Object::Array(widths)),
            ("CIDToGIDMap", name("Identity")),
        ]));

        let mut to_unicode = Stream::new(Dictionary::new(), self.to_unicode_cmap().into_bytes());
        let _ = to_unicode.compress();
        let to_unicode = out.add_object(to_unicode);

        Ok(out.add_object(Dictionary::from_iter([
            ("Type", name("Font")),
            ("Subtype", name("Type0")),
            ("BaseFont", name(&base_font)),
            ("Encoding", name("Identity-H")),
            (
                "DescendantFonts",
                Object::Array(vec![Object::Reference(cid_font)]),
            ),
            ("ToUnicode", Object::Reference(to_unicode)),
        ])))
    }

    /// A `/ToUnicode` CMap: 2-byte glyph id → UTF-16BE.
    fn to_unicode_cmap(&self) -> String {
        let mut cmap = String::from(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
             /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
             /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
             1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
        );
        // At most 100 entries per section (a PostScript limit).
        let entries: Vec<_> = self.chars.iter().collect();
        for chunk in entries.chunks(100) {
            let _ = writeln!(cmap, "{} beginbfchar", chunk.len());
            for (gid, ch) in chunk {
                let utf16: String = ch
                    .encode_utf16(&mut [0; 2])
                    .iter()
                    .map(|u| format!("{u:04X}"))
                    .collect();
                let _ = writeln!(cmap, "<{gid:04X}> <{utf16}>");
            }
            cmap.push_str("endbfchar\n");
        }
        cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        cmap
    }

    /// Six capital letters naming this subset (`ABCDEF+PalimSans`), derived from the
    /// glyphs it holds, so the same edits always give the same file.
    fn subset_tag(&self) -> String {
        let mut hash: u32 = 2_166_136_261; // FNV-1a
        for ch in self.chars.values() {
            hash = (hash ^ *ch as u32).wrapping_mul(16_777_619);
        }
        hash ^= self.face as u32;
        (0..6)
            .map(|i| char::from(b'A' + ((hash >> (i * 5)) % 26) as u8))
            .collect()
    }
}

fn name(n: &str) -> Object {
    Object::Name(n.as_bytes().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::Font;

    #[test]
    fn every_face_covers_polish_czech_greek_cyrillic() {
        for face in Face::ALL {
            let texts = [
                "Zażółć gęślą jaźń",
                "Příliš žluťoučký",
                "Ωμέγα",
                "Привіт, Ґанок",
                "€ — „…”",
            ];
            assert!(EmbeddedFont::for_texts(face, texts).is_ok(), "{face:?}");
            assert_eq!(EmbeddedFont::for_texts(face, ["ok 😀"]).err(), Some('😀'));
            assert_eq!(EmbeddedFont::for_texts(face, ["中文"]).err(), Some('中'));
        }
    }

    #[test]
    fn picks_a_face_like_the_original() {
        assert_eq!(Face::like(Some("Helvetica")), Face::Sans);
        assert_eq!(Face::like(Some("Arial-BoldMT")), Face::SansBold);
        assert_eq!(Face::like(Some("TimesNewRomanPSMT")), Face::Serif);
        assert_eq!(Face::like(Some("DejaVuSerif-Bold")), Face::SerifBold);
        assert_eq!(Face::like(Some("DejaVuSans")), Face::Sans);
        assert_eq!(Face::like(Some("LiberationMono")), Face::Sans);
        assert_eq!(Face::like(None), Face::Sans);
    }

    #[test]
    fn written_font_decodes_and_measures_like_any_other() {
        let text = "Łódź, 1 234,56 zł";
        let font = EmbeddedFont::for_texts(Face::Sans, [text]).unwrap();
        let mut out = lopdf::Document::with_version("1.7");
        let id = font.write(&mut out).unwrap();
        let bytes = font.encode(text);
        assert_eq!(bytes.len(), 2 * text.chars().count());

        // Load it with our own font reader, from a saved and re-parsed file.
        let mut saved = Vec::new();
        out.save_to(&mut saved).unwrap();
        let doc = crate::Document::open(saved).unwrap();
        let dict = doc.lopdf().get_dictionary(id).unwrap();
        let loaded = Font::load(&doc, dict);
        assert_eq!(loaded.decode(&bytes), text);
        // Liberation Sans is metric-compatible with Arial: "Ł" is 556/1000 em wide.
        let widths: Vec<f64> = loaded
            .glyphs(&bytes)
            .iter()
            .map(|g| (g.width * 1000.0).round())
            .collect();
        assert_eq!(widths[0], 556.0);
        assert!(loaded.ascent > 800.0 && loaded.descent < -150.0);
    }

    #[test]
    fn the_subset_is_small_and_named_deterministically() {
        let a = EmbeddedFont::for_texts(Face::Serif, ["abc"]).unwrap();
        let b = EmbeddedFont::for_texts(Face::Serif, ["abc"]).unwrap();
        assert_eq!(a.subset_tag(), b.subset_tag());
        assert!(a.subset_tag().chars().all(|c| c.is_ascii_uppercase()));
        let subset = subsetter::subset(Face::Serif.data(), 0, &a.remapper).unwrap();
        assert!(subset.len() < 4_000, "{} bytes", subset.len());
    }
}

//! Simple-font encodings: one byte → one character (ISO 32000-1, §9.6.6).
//!
//! A simple font's `/Encoding` is either a name (`/WinAnsiEncoding`) or a dictionary
//! `<< /BaseEncoding /WinAnsiEncoding /Differences [ 128 /aogonek /lslash 200 /zacute ] >>`.
//! `/Differences` replaces single codes with *glyph names*; the Adobe Glyph List turns
//! a glyph name back into a character.

use lopdf::Object;

use super::tables::{GLYPH_NAMES, MAC_ROMAN, STANDARD, WIN_ANSI};

/// code → character for codes 0..=255 (boxed: 1 KiB is too big to move around).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SimpleEncoding(Box<[Option<char>; 256]>);

impl SimpleEncoding {
    pub fn win_ansi() -> Self {
        SimpleEncoding(Box::new(WIN_ANSI))
    }

    pub fn standard() -> Self {
        SimpleEncoding(Box::new(STANDARD))
    }

    /// A base encoding by name; `None` for names we don't know (e.g. MacExpertEncoding).
    pub fn named(name: &[u8]) -> Option<Self> {
        match name {
            b"WinAnsiEncoding" => Some(SimpleEncoding(Box::new(WIN_ANSI))),
            b"MacRomanEncoding" => Some(SimpleEncoding(Box::new(MAC_ROMAN))),
            b"StandardEncoding" => Some(SimpleEncoding(Box::new(STANDARD))),
            _ => None,
        }
    }

    pub fn get(&self, code: u8) -> Option<char> {
        self.0[code as usize]
    }

    /// Apply a `/Differences` array: a number sets the next code, each name that follows
    /// replaces that code and moves to the next one.
    pub fn apply_differences(&mut self, differences: &[Object]) {
        let mut code: Option<usize> = None;
        for item in differences {
            match item {
                Object::Integer(n) => code = usize::try_from(*n).ok(),
                Object::Name(name) => {
                    if let Some(c) = code.filter(|&c| c < 256) {
                        self.0[c] = glyph_char(&String::from_utf8_lossy(name));
                        code = Some(c + 1);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Glyph name → character: Adobe Glyph List, then the `uniXXXX` / `uXXXX[XX]` forms.
/// Suffixes after a dot are variants of the same character (`a.sc` → `a`).
pub(crate) fn glyph_char(name: &str) -> Option<char> {
    let base = name.split('.').next().unwrap_or(name);
    if let Ok(i) = GLYPH_NAMES.binary_search_by(|(n, _)| (*n).cmp(base)) {
        return Some(GLYPH_NAMES[i].1);
    }
    let hex = base
        .strip_prefix("uni")
        .filter(|h| h.len() >= 4)
        .map(|h| &h[..4])
        .or_else(|| {
            base.strip_prefix('u')
                .filter(|h| (4..=6).contains(&h.len()))
        })?;
    u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win_ansi_has_latin1_and_cp1252_extras() {
        let enc = SimpleEncoding::win_ansi();
        assert_eq!(enc.get(b'A'), Some('A'));
        assert_eq!(enc.get(0xF3), Some('ó'));
        assert_eq!(enc.get(0x80), Some('€'));
        assert_eq!(enc.get(0x81), None);
    }

    #[test]
    fn standard_encoding_differs_from_ascii() {
        let enc = SimpleEncoding::standard();
        assert_eq!(enc.get(b'a'), Some('a'));
        assert_eq!(enc.get(0x27), Some('’')); // quoteright
        assert_eq!(enc.get(0xE8), Some('Ł'));
    }

    #[test]
    fn differences_replace_codes_by_glyph_name() {
        let mut enc = SimpleEncoding::win_ansi();
        enc.apply_differences(&[
            Object::Integer(128),
            Object::Name(b"aogonek".to_vec()),
            Object::Name(b"lslash".to_vec()),
            Object::Integer(200),
            Object::Name(b"uni017A".to_vec()),
            Object::Name(b"no-such-glyph".to_vec()),
        ]);
        assert_eq!(enc.get(128), Some('ą'));
        assert_eq!(enc.get(129), Some('ł'));
        assert_eq!(enc.get(200), Some('ź'));
        assert_eq!(enc.get(201), None);
        assert_eq!(enc.get(b'A'), Some('A'), "other codes stay");
    }

    #[test]
    fn glyph_names() {
        assert_eq!(glyph_char("zacute"), Some('ź'));
        assert_eq!(glyph_char("fi"), Some('ﬁ'));
        assert_eq!(glyph_char("a.sc"), Some('a'));
        assert_eq!(glyph_char("uni0105"), Some('ą'));
        assert_eq!(glyph_char("u1F600"), Some('😀'));
        assert_eq!(glyph_char("g123"), None);
    }
}

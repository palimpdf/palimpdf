//! `/ToUnicode` CMaps: character code → Unicode text (ISO 32000-1, §9.10.3).
//!
//! A CMap is a small PostScript-like program. We only need three sections of it:
//!
//! ```text
//! begincodespacerange  <00> <FF>          endcodespacerange   ← how many bytes a code has
//! beginbfchar          <03> <0041>        endbfchar           ← one code → text
//! beginbfrange         <10> <1A> <0030>   endbfrange          ← a range of codes → text
//!                      <20> <21> [<0066 0069> <0066 006C>]    ← … or → a list of texts
//! ```
//!
//! Targets are UTF-16BE, so one code can map to several characters (ligature "fi")
//! or to a surrogate pair (emoji).

use std::collections::HashMap;

/// Largest bfrange we expand; protects against hostile files.
const MAX_RANGE: u32 = 0x1_0000;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ToUnicode {
    /// (code length in bytes, code) → text
    map: HashMap<(usize, u32), String>,
    /// (code length in bytes, lowest, highest) from `begincodespacerange`.
    codespace: Vec<(usize, u32, u32)>,
}

impl ToUnicode {
    /// Parse a CMap. Never fails: whatever can't be understood is skipped.
    pub fn parse(data: &[u8]) -> ToUnicode {
        let tokens = tokenize(data);
        let mut cmap = ToUnicode::default();
        let mut i = 0;

        while i < tokens.len() {
            match &tokens[i] {
                Token::Word(w) if w == "begincodespacerange" => {
                    i += 1;
                    while let [Token::Hex(lo), Token::Hex(hi), ..] = &tokens[i..] {
                        cmap.codespace.push((lo.len(), code(lo), code(hi)));
                        i += 2;
                    }
                }
                Token::Word(w) if w == "beginbfchar" => {
                    i += 1;
                    while let [Token::Hex(src), Token::Hex(dst), ..] = &tokens[i..] {
                        cmap.map
                            .insert((src.len(), code(src)), utf16be_to_string(dst));
                        i += 2;
                    }
                }
                Token::Word(w) if w == "beginbfrange" => {
                    i += 1;
                    loop {
                        match &tokens[i..] {
                            [Token::Hex(lo), Token::Hex(hi), Token::Hex(dst), ..] => {
                                cmap.put_range(lo, hi, |offset| increment_last(dst, offset));
                                i += 3;
                            }
                            [Token::Hex(lo), Token::Hex(hi), Token::Array(dsts), ..] => {
                                cmap.put_range(lo, hi, |offset| {
                                    dsts.get(offset as usize).map(|d| utf16be_to_string(d))
                                });
                                i += 3;
                            }
                            _ => break,
                        }
                    }
                }
                _ => i += 1,
            }
        }
        cmap
    }

    fn put_range(&mut self, lo: &[u8], hi: &[u8], mut target: impl FnMut(u32) -> Option<String>) {
        let (start, end) = (code(lo), code(hi));
        if end < start || end - start >= MAX_RANGE {
            return;
        }
        for offset in 0..=(end - start) {
            if let Some(text) = target(offset) {
                self.map.insert((lo.len(), start + offset), text);
            }
        }
    }

    /// Text for a code of `len` bytes.
    pub fn get(&self, len: usize, code: u32) -> Option<&str> {
        self.map.get(&(len, code)).map(String::as_str)
    }

    /// How many bytes the code starting at `bytes` has, according to the codespace
    /// ranges (shortest match first). `None` if the CMap declares no codespace.
    pub fn code_len(&self, bytes: &[u8]) -> Option<usize> {
        let mut lengths: Vec<usize> = self.codespace.iter().map(|(len, _, _)| *len).collect();
        lengths.sort_unstable();
        lengths.dedup();
        lengths.into_iter().find(|&len| {
            bytes.len() >= len && {
                let c = code(&bytes[..len]);
                self.codespace
                    .iter()
                    .any(|&(l, lo, hi)| l == len && (lo..=hi).contains(&c))
            }
        })
    }
}

/// Big-endian bytes → number: `[0x01, 0x02]` → `0x0102`.
pub(crate) fn code(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0, |acc, &b| (acc << 8) | b as u32)
}

/// bfrange with a single target: code `lo + offset` maps to the target with its last
/// UTF-16 unit increased by `offset` (`<0041>` → A, B, C …).
fn increment_last(dst: &[u8], offset: u32) -> Option<String> {
    let mut units = utf16_units(dst);
    let last = units.last_mut()?;
    *last = last.wrapping_add(offset as u16);
    Some(String::from_utf16_lossy(&units))
}

/// `"00410042"` → `[0x00, 0x41, 0x00, 0x42]`. Whitespace is ignored; an odd number of
/// digits is padded with a final `0` (as the PDF spec says). `None` for a non-hex digit.
pub(crate) fn hex_to_bytes(hex: &str) -> Option<Vec<u8>> {
    let digits: Vec<char> = hex.chars().filter(|c| !c.is_whitespace()).collect();
    digits
        .chunks(2)
        .map(|pair| {
            let hi = pair[0].to_digit(16)?;
            let lo = match pair.get(1) {
                Some(c) => c.to_digit(16)?,
                None => 0,
            };
            Some((hi * 16 + lo) as u8)
        })
        .collect()
}

/// UTF-16BE bytes → text. Broken input becomes U+FFFD instead of an error.
pub(crate) fn utf16be_to_string(bytes: &[u8]) -> String {
    String::from_utf16_lossy(&utf16_units(bytes))
}

/// Big-endian byte pairs → UTF-16 code units; an odd last byte is ignored.
fn utf16_units(bytes: &[u8]) -> Vec<u16> {
    let (pairs, _odd) = bytes.as_chunks::<2>();
    pairs.iter().map(|&pair| u16::from_be_bytes(pair)).collect()
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Hex(Vec<u8>),
    Array(Vec<Vec<u8>>),
    Word(String),
}

/// Just enough of PostScript for CMaps: `<hex>`, `[<hex> …]`, words; `% comments`,
/// `(strings)`, names and dictionaries are skipped or kept as plain words.
fn tokenize(data: &[u8]) -> Vec<Token> {
    let text = String::from_utf8_lossy(data);
    let mut chars = text.chars().peekable();
    let mut tokens = Vec::new();
    let mut array: Option<Vec<Vec<u8>>> = None;

    while let Some(c) = chars.next() {
        match c {
            '%' => while chars.next_if(|&c| c != '\n' && c != '\r').is_some() {},
            '<' if chars.peek() == Some(&'<') => {
                chars.next();
                tokens.push(Token::Word("<<".into()));
            }
            '<' => {
                let hex: String = std::iter::from_fn(|| chars.next_if(|&c| c != '>')).collect();
                chars.next(); // '>'
                if let Some(bytes) = hex_to_bytes(&hex) {
                    match array.as_mut() {
                        Some(items) => items.push(bytes),
                        None => tokens.push(Token::Hex(bytes)),
                    }
                }
            }
            '[' => array = Some(Vec::new()),
            ']' => {
                if let Some(items) = array.take() {
                    tokens.push(Token::Array(items));
                }
            }
            '(' => {
                let mut depth = 1;
                for c in chars.by_ref() {
                    match c {
                        '(' => depth += 1,
                        ')' => depth -= 1,
                        _ => {}
                    }
                    if depth == 0 {
                        break;
                    }
                }
            }
            c if c.is_whitespace() => {}
            c => {
                let mut word = c.to_string();
                while let Some(c) =
                    chars.next_if(|c| !c.is_whitespace() && !"<>[]()%/".contains(*c))
                {
                    word.push(c);
                }
                tokens.push(Token::Word(word));
            }
        }
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_to_bytes_reads_pairs_of_digits() {
        assert_eq!(hex_to_bytes("00410042"), Some(vec![0x00, 0x41, 0x00, 0x42]));
        assert_eq!(hex_to_bytes("fF"), Some(vec![0xFF]));
        assert_eq!(hex_to_bytes(""), Some(vec![]));
    }

    #[test]
    fn hex_to_bytes_ignores_whitespace_and_pads_odd_input() {
        assert_eq!(hex_to_bytes("00 41\n42"), Some(vec![0x00, 0x41, 0x42]));
        assert_eq!(hex_to_bytes("414"), Some(vec![0x41, 0x40]));
    }

    #[test]
    fn hex_to_bytes_rejects_non_hex() {
        assert_eq!(hex_to_bytes("4G"), None);
        assert_eq!(hex_to_bytes("zz"), None);
    }

    #[test]
    fn utf16be_to_string_decodes_text() {
        assert_eq!(utf16be_to_string(&[0x00, 0x41, 0x01, 0x05]), "Aą");
        assert_eq!(utf16be_to_string(&[0xD8, 0x3D, 0xDE, 0x00]), "😀"); // surrogate pair
        assert_eq!(utf16be_to_string(&[0xD8, 0x3D]), "\u{FFFD}"); // lone surrogate
        assert_eq!(utf16be_to_string(&[]), "");
    }

    const CMAP: &str = r#"
/CIDInit /ProcSet findresource begin
12 dict begin
begincmap
/CMapName /Test def
1 begincodespacerange
<0000> <FFFF>
endcodespacerange
3 beginbfchar
<0003> <0041>          % A
<0004> <0066 0069>     % ligature fi
<0005> <D83D DE00>     % emoji
endbfchar
2 beginbfrange
<0010> <0012> <0105>   % ą ć? no: ą, Ć… — consecutive code points
<0020> <0021> [<0142> <00F3>]
endbfrange
endcmap
"#;

    #[test]
    fn parses_bfchar_and_bfrange() {
        let cmap = ToUnicode::parse(CMAP.as_bytes());
        assert_eq!(cmap.get(2, 0x0003), Some("A"));
        assert_eq!(cmap.get(2, 0x0004), Some("fi"));
        assert_eq!(cmap.get(2, 0x0005), Some("😀"));
        assert_eq!(cmap.get(2, 0x0010), Some("\u{105}"));
        assert_eq!(cmap.get(2, 0x0012), Some("\u{107}"));
        assert_eq!(cmap.get(2, 0x0020), Some("ł"));
        assert_eq!(cmap.get(2, 0x0021), Some("ó"));
        assert_eq!(cmap.get(2, 0x0013), None);
        assert_eq!(cmap.get(1, 0x03), None, "code length matters");
    }

    #[test]
    fn knows_code_lengths_from_the_codespace() {
        let cmap = ToUnicode::parse(CMAP.as_bytes());
        assert_eq!(cmap.code_len(&[0x00, 0x03, 0x00]), Some(2));
        assert_eq!(cmap.code_len(&[0x00]), None);
        assert_eq!(ToUnicode::parse(b"").code_len(&[1, 2]), None);
    }

    #[test]
    fn survives_garbage() {
        let cmap = ToUnicode::parse(b"beginbfchar <zz> ( unclosed [ <0041 endbfrange");
        assert_eq!(cmap.get(1, 0), None);
    }
}

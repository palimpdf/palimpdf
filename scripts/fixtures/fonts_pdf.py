#!/usr/bin/env python3
"""Write fixtures/pdfs/fonts.pdf — one font of each kind, numbers easy to check by hand.

F1  Type1 Helvetica, WinAnsi + /Differences (128 aogonek, lslash, zacute, uni017C),
    own /Widths: space 250, codes 33..127 → 500, 128..131 → 600.
F2  TrueType ArialMT, no /Encoding, no /Widths (→ Helvetica metrics), /ToUnicode that
    overrides codes: A→Ł, a..c→ą Ć ć.
F3  Type0 Identity-H over a CIDFontType2: /DW 1000, /W [1 [600 700] 10 12 400];
    /ToUnicode: 1→H, 2→i, 10→"fi" (ligature), 11→😀 (surrogate pair), 12→space; 5 unmapped.
F9  used but missing from /Resources → fallback font (width 500).

Remember: Tc, Tw, Tz… belong to the graphics state, not to BT…ET — reset them.

Usage: python3 scripts/fixtures/fonts_pdf.py
"""
from pathlib import Path

OUT = Path(__file__).resolve().parents[2] / "fixtures/pdfs/fonts.pdf"


def stream(dict_body: str, data: bytes) -> bytes:
    return f"<< {dict_body} /Length {len(data)} >>\nstream\n".encode() + data + b"\nendstream"


content = b"""BT
/F1 20 Tf
72 750 Td
(Za\\200\\201\\202\\203 ) Tj
(next) Tj
ET
BT
/F1 10 Tf
5 Tw 1 Tc
72 700 Td
(a b) Tj
50 Tz
(a b) Tj
0 Tw 0 Tc 100 Tz
ET
BT
/F2 10 Tf
72 650 Td
(Aabc) Tj
ET
BT
/F3 10 Tf
3 Tw
72 600 Td
<00010002> Tj
[<000A> -500 <000B000C0005000B>] TJ
ET
BT
/F9 10 Tf
72 550 Td
(abc) Tj
ET
"""

to_unicode_f2 = b"""/CIDInit /ProcSet findresource begin
12 dict begin
begincmap
/CMapName /F2-UTF16 def
1 begincodespacerange
<00> <FF>
endcodespacerange
1 beginbfchar
<41> <0141>
endbfchar
1 beginbfrange
<61> <63> [<0105> <0106> <0107>]
endbfrange
endcmap
CMapName currentdict /CMap defineresource pop
end
end
"""

to_unicode_f3 = b"""/CIDInit /ProcSet findresource begin
12 dict begin
begincmap
/CMapName /F3-UTF16 def
1 begincodespacerange
<0000> <FFFF>
endcodespacerange
4 beginbfchar
<0001> <0048>
<0002> <0069>
<000A> <00660069>
<000B> <D83DDE00>
endbfchar
1 beginbfrange
<000C> <000C> <0020>
endbfrange
endcmap
CMapName currentdict /CMap defineresource pop
end
end
"""

f1_widths = " ".join(["250"] + ["500"] * (127 - 33 + 1) + ["600"] * 4)

objects = [
    b"<< /Type /Catalog /Pages 2 0 R >>",
    b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] "
    b"/Resources << /Font << /F1 5 0 R /F2 6 0 R /F3 8 0 R >> >> /Contents 4 0 R >>",
    stream("", content),
    (
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica "
        "/Encoding << /Type /Encoding /BaseEncoding /WinAnsiEncoding "
        "/Differences [128 /aogonek /lslash /zacute /uni017C] >> "
        f"/FirstChar 32 /LastChar 131 /Widths [{f1_widths}] >>"
    ).encode(),
    b"<< /Type /Font /Subtype /TrueType /BaseFont /ArialMT /ToUnicode 7 0 R >>",
    stream("", to_unicode_f2),
    b"<< /Type /Font /Subtype /Type0 /BaseFont /DejaVuSans /Encoding /Identity-H "
    b"/DescendantFonts [9 0 R] /ToUnicode 10 0 R >>",
    b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /DejaVuSans "
    b"/CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> "
    b"/FontDescriptor 11 0 R /DW 1000 /W [1 [600 700] 10 12 400] >>",
    stream("", to_unicode_f3),
    b"<< /Type /FontDescriptor /FontName /DejaVuSans /Flags 32 /FontBBox [-1021 -463 1793 1232] "
    b"/ItalicAngle 0 /Ascent 928 /Descent -236 /CapHeight 729 /StemV 80 >>",
    b"<< /Producer (pdf-editor test fixture) /Title (Fonts) >>",
]

out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
offsets = []
for i, body in enumerate(objects, start=1):
    offsets.append(len(out))
    out += f"{i} 0 obj\n".encode() + body + b"\nendobj\n"
xref = len(out)
out += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
for off in offsets:
    out += f"{off:010d} 00000 n \n".encode()
out += (
    f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R /Info {len(objects)} 0 R >>\n"
    f"startxref\n{xref}\n%%EOF\n"
).encode()
OUT.write_bytes(out)
print(f"wrote {OUT} ({len(out)} bytes)")

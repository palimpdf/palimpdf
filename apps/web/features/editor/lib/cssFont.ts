/** CSS font properties for an input that should look like a PDF font. */
export interface CssFont {
  fontFamily: string;
  fontWeight: "normal" | "bold";
  fontStyle: "normal" | "italic";
}

const SANS = 'Arial, Helvetica, "Liberation Sans", sans-serif';
const SERIF = '"Times New Roman", Times, "Liberation Serif", serif';
const MONO = '"Courier New", Courier, "Liberation Mono", monospace';

/**
 * Family names to try for a PDF font name, if the font is installed:
 * `TimesNewRomanPS-BoldMT` → `TimesNewRoman`, `Times New Roman`.
 */
export function familyNames(fontName: string): string[] {
  const base = (fontName.split(/[-,]/)[0] ?? "").replace(/(PSMT|PS|MT)$/, "");
  const spaced = base.replace(/([a-z])([A-Z])/g, "$1 $2").replace("Deja Vu", "DejaVu");
  return [...new Set([base, spaced])].filter((name) => name.length > 0);
}

/**
 * A look-alike for a PDF font, from its name (`Arial-BoldMT`, `TimesNewRomanPS-ItalicMT`,
 * `DejaVuSerif`…). The browser can't use the PDF's own (subset) font for typing, so we
 * try the font itself if it's installed, then the closest common family, with the
 * right weight and style. Same sans/serif/bold rules as the core uses (`Face::like`)
 * when it has to embed a font for the new text.
 */
export function cssFont(fontName: string | null): CssFont {
  const name = (fontName ?? "").toLowerCase();
  const mono = /courier|mono|consol|menlo/.test(name);
  const serif = !mono && !name.includes("sans") && /times|serif|georgia|garamond|cambria|roman|minion|palatino|book/.test(name);
  const own = fontName ? familyNames(fontName).map((n) => `"${n}"`) : [];
  return {
    fontFamily: [...own, mono ? MONO : serif ? SERIF : SANS].join(", "),
    fontWeight: /bold|black|heavy|semibold|demi/.test(name) ? "bold" : "normal",
    fontStyle: /italic|oblique/.test(name) ? "italic" : "normal",
  };
}

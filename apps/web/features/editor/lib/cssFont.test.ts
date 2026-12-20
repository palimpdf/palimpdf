import { describe, expect, it } from "vitest";
import { cssFont, familyNames } from "./cssFont";

describe("cssFont", () => {
  it.each([
    ["Helvetica", "sans-serif", "normal", "normal"],
    ["Arial-BoldMT", "sans-serif", "bold", "normal"],
    ["TimesNewRomanPS-ItalicMT", "serif", "normal", "italic"],
    ["Times-BoldItalic", "serif", "bold", "italic"],
    ["DejaVuSerif-Bold", "serif", "bold", "normal"],
    ["DejaVuSans-Oblique", "sans-serif", "normal", "italic"],
    ["LiberationMono", "monospace", "normal", "normal"],
    ["CourierNewPSMT", "monospace", "normal", "normal"],
    [null, "sans-serif", "normal", "normal"],
  ])("%s → %s %s %s", (name, family, weight, style) => {
    const font = cssFont(name);
    expect(font.fontFamily.endsWith(family)).toBe(true);
    expect(font.fontWeight).toBe(weight);
    expect(font.fontStyle).toBe(style);
  });

  it("tries the font itself first, if it is installed", () => {
    expect(familyNames("TimesNewRomanPS-BoldMT")).toEqual(["TimesNewRoman", "Times New Roman"]);
    expect(familyNames("ArialMT")).toEqual(["Arial"]);
    expect(familyNames("DejaVuSerif-Bold")).toEqual(["DejaVuSerif", "DejaVu Serif"]);
    expect(familyNames("Calibri,Bold")).toEqual(["Calibri"]);
    expect(cssFont("OpenSans-Regular").fontFamily.startsWith('"OpenSans", "Open Sans", Arial')).toBe(true);
    expect(cssFont(null).fontFamily.startsWith("Arial")).toBe(true);
  });
});

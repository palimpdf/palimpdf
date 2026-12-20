import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { viewportFor } from "@/lib/coords";
import type { Editing } from "@/store";
import { a4, paragraph, styledText, text } from "@/test/fixtures";
import { TextEditor } from "./TextEditor";

// jsdom has no canvas to measure fonts: the editor then fills the line's box.
vi.mock("../lib/textMetrics", () => ({ measureLine: () => null }));

type TextElement = Extract<typeof text, { type: "text" }>;

function setup(element = styledText as TextElement, { scale = 1, phase = "open" as Editing["phase"] } = {}) {
  const onCommit = vi.fn();
  const onCancel = vi.fn();
  const onChange = vi.fn();
  const props = { element, viewport: viewportFor(a4, scale), caret: null, onChange, onCommit, onCancel };
  const view = render(<TextEditor {...props} phase={phase} />);
  const editor = screen.getByRole("textbox", { name: "Edit text" });
  return { editor, onCommit, onCancel, onChange, rerender: (p: Editing["phase"]) => view.rerender(<TextEditor {...props} phase={p} />) };
}

describe("TextEditor", () => {
  it("shows the line as its styled pieces, focused, caret at the end", () => {
    const { editor } = setup();
    expect(editor).toHaveTextContent("Bold and italic");
    expect(editor).toHaveFocus();
    const pieces = editor.querySelectorAll<HTMLElement>("[data-style]");
    expect(pieces).toHaveLength(3);
    const style = (i: number) => pieces[i]?.style;
    expect([style(0)?.fontWeight, style(0)?.fontStyle]).toEqual(["bold", "normal"]);
    expect([style(1)?.fontWeight, style(1)?.fontStyle]).toEqual(["normal", "normal"]);
    expect([style(2)?.fontStyle, style(2)?.color]).toEqual(["italic", "rgb(204, 0, 0)"]);
    expect(style(0)?.fontFamily).toContain("serif");
    const selection = window.getSelection();
    expect(selection?.isCollapsed).toBe(true);
    expect(selection?.anchorNode && pieces[2]?.contains(selection.anchorNode)).toBe(true);
  });

  it("sits over the line at the page zoom", () => {
    const { editor } = setup(text as TextElement, { scale: 2 });
    // PDF y 756.274 + 16.65 = 772.924 → screen top (842 − 772.924) × 2
    expect(editor).toHaveStyle({ left: "144px", fontSize: "36px" });
    expect(Number.parseFloat(editor.style.top)).toBeCloseTo(138.152);
  });

  it("Enter saves every piece with its style — once", async () => {
    const { editor, onCommit } = setup();
    await userEvent.type(editor, "!{Enter}");
    fireEvent.blur(editor);
    expect(onCommit).toHaveBeenCalledExactlyOnceWith([
      { text: "Bold ", style: 0 },
      { text: "and ", style: 1 },
      { text: "italic!", style: 2 },
    ]);
  });

  it("clicking away saves too", () => {
    const { editor, onCommit } = setup();
    fireEvent.blur(editor);
    expect(onCommit).toHaveBeenCalledOnce();
  });

  it("Escape cancels", async () => {
    const { editor, onCommit, onCancel } = setup();
    await userEvent.type(editor, "x{Escape}");
    fireEvent.blur(editor);
    expect(onCancel).toHaveBeenCalledOnce();
    expect(onCommit).not.toHaveBeenCalled();
  });

  it("blocks the browser's own bold/italic and line breaks", () => {
    const { editor } = setup();
    for (const key of ["b", "i", "u"]) {
      expect(fireEvent.keyDown(editor, { key, ctrlKey: true })).toBe(false); // default prevented
    }
    expect(fireEvent.keyDown(editor, { key: "a", ctrlKey: true })).toBe(true);
  });

  it("shows only the caret while the page still shows the line; read-only while closing", async () => {
    const { editor, rerender, onChange } = setup(styledText as TextElement, { phase: "opening" });
    const pieces = () => [...editor.querySelectorAll<HTMLElement>("[data-style]")];
    expect(pieces().map((p) => p.style.color)).toEqual(["transparent", "transparent", "transparent"]);
    expect(pieces()[2]?.style.caretColor).toBe("rgb(204, 0, 0)");

    await userEvent.type(editor, "x");
    expect(onChange).toHaveBeenCalled(); // → the page drops the line, then "open"
    rerender("open");
    expect(pieces()[2]?.style.color).toBe("rgb(204, 0, 0)");
    expect(editor).toHaveAttribute("contenteditable", "true");
    rerender("closing");
    expect(editor).toHaveAttribute("contenteditable", "false");
    expect(editor).toHaveTextContent("Bold and italic");
  });

  it("a paragraph wraps like the original: width, alignment, indent, line distance", () => {
    const { editor } = setup(paragraph as TextElement);
    expect(editor.style.whiteSpace).toBe("pre-wrap");
    expect(editor.getAttribute("style")).toMatch(/text-align[^:]*: justify/); // jsdom spells it oddly
    expect(editor).toHaveStyle({ width: "340px", textIndent: "28.3px", lineHeight: "15.75px" });
  });
});

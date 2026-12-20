"use client";

import { type ClipboardEvent, type KeyboardEvent, useEffect, useRef, useState } from "react";
import type { EditSpan, PageElement } from "@/lib/core";
import type { Viewport } from "@/lib/coords";
import type { Editing } from "@/store";
import { cssFont } from "../lib/cssFont";
import { readSpans } from "../lib/spans";
import { measureReferenceLine, textLayout } from "../lib/textLayout";

type TextElement = Extract<PageElement, { type: "text" }>;

/**
 * Edits one paragraph right on the page, like a word processor: same place, size,
 * colors, line distance and alignment, look-alike fonts, wrapping at the paragraph's
 * width — and every piece keeps its own style (**bold**, *italic*…), because the text
 * is shown as its spans and text typed into a span takes its style.
 *
 * - The caret starts where the user clicked (`caret`, CSS px from the paragraph box's
 *   top-left corner; null = at the end).
 * - Enter or clicking away saves (`onCommit` with the pieces), Escape cancels.
 *   Saving no text at all deletes the line.
 * - `phase` (see `Editing`): only the caret while "opening" (the page still shows the
 *   line; `onChange` on the first change starts the swap), read-only while "closing"
 *   (until the page shows the result) — so nothing flickers.
 * - Its text sits on the original baselines, its first line as wide as the original
 *   (`textLayout`), so the swap from the page's text to the editor's barely moves.
 * - The core wraps the saved text again with the real fonts; the editor's line breaks
 *   (browser fonts) are a close preview of that.
 *
 * The content is not controlled by React after the first render: re-rendering it would
 * move the caret. `readSpans` reads it back from the DOM.
 */
export function TextEditor({
  element,
  viewport,
  caret,
  phase,
  onChange,
  onCommit,
  onCancel,
}: {
  element: TextElement;
  viewport: Viewport;
  caret: Editing["caret"];
  phase: Editing["phase"];
  onChange: () => void;
  onCommit: (spans: EditSpan[]) => void;
  onCancel: () => void;
}) {
  const editor = useRef<HTMLDivElement>(null);
  const finished = useRef(false); // Enter is followed by blur — finish only once
  const [initial] = useState(element.spans); // see "not controlled" above
  const fontSize = element.fontSize * viewport.scale;
  const [metrics] = useState(() => measureReferenceLine(element, fontSize));
  const layout = textLayout(element, viewport, metrics);
  const hidden = phase === "opening"; // text invisible, caret visible

  useEffect(() => {
    const el = editor.current;
    if (!el) return;
    el.focus();
    placeCaret(el, caret);
    // Only when editing starts — later the caret belongs to the user.
  }, [caret]);

  function finish(save: boolean) {
    if (finished.current || !editor.current) return;
    finished.current = true;
    if (save) onCommit(readSpans(editor.current));
    else onCancel();
  }

  function onKeyDown(e: KeyboardEvent<HTMLDivElement>) {
    const mod = e.ctrlKey || e.metaKey;
    if (e.key === "Enter") {
      e.preventDefault(); // Enter saves; lines break by themselves
      finish(true);
    } else if (e.key === "Escape") {
      e.preventDefault();
      finish(false);
    } else if (mod && ["b", "i", "u"].includes(e.key.toLowerCase())) {
      e.preventDefault(); // the browser's own bold/italic would add tags we can't save
    }
  }

  function onPaste(e: ClipboardEvent<HTMLDivElement>) {
    e.preventDefault(); // plain text only, on one line
    const text = e.clipboardData.getData("text/plain").replace(/[\r\n]+/g, " ");
    document.execCommand("insertText", false, text);
  }

  return (
    <div
      ref={editor}
      // Not an <input>: a line in several styles needs rich text (contenteditable).
      // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role
      role="textbox"
      tabIndex={0}
      aria-label="Edit text"
      aria-multiline={false}
      data-testid={`line-editor-${element.id}`}
      data-phase={phase}
      contentEditable={phase !== "closing"}
      suppressContentEditableWarning
      spellCheck={false}
      onKeyDown={onKeyDown}
      onInput={onChange}
      onPaste={onPaste}
      onBlur={() => finish(true)}
      className="absolute z-10 outline-none"
      style={layout}
    >
      {initial.map((span, style) => (
        <span
          key={style} // the spans never change after mount, so the index is stable
          data-style={style}
          style={{ ...cssFont(span.fontName), color: hidden ? "transparent" : span.color, caretColor: span.color }}
        >
          {span.text}
        </span>
      ))}
    </div>
  );
}

/** Put the caret at `caret` (CSS px from the top-left corner of `el`; null: at the end). */
function placeCaret(el: HTMLElement, caret: Editing["caret"]) {
  const selection = window.getSelection();
  if (!selection) return;
  const range = document.createRange();
  const rect = el.getBoundingClientRect();
  const point = caret === null ? null : caretAt(rect.left + caret.x, rect.top + caret.y);
  if (point && el.contains(point.node)) {
    range.setStart(point.node, point.offset);
  } else {
    // At the end of the last piece (inside it, so typing continues in its style).
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    let last: Node | null = null;
    for (let node = walker.nextNode(); node; node = walker.nextNode()) last = node;
    if (last) range.setStart(last, last.textContent?.length ?? 0);
    else range.setStart(el, el.childNodes.length);
  }
  range.collapse(true);
  selection.removeAllRanges();
  selection.addRange(range);
}

/** The text position under a screen point (Chrome/Safari and Firefox spell it differently). */
function caretAt(x: number, y: number): { node: Node; offset: number } | null {
  const doc = document as Document & {
    caretPositionFromPoint?: (x: number, y: number) => { offsetNode: Node; offset: number } | null;
    caretRangeFromPoint?: (x: number, y: number) => Range | null;
  };
  const position = doc.caretPositionFromPoint?.(x, y);
  if (position) return { node: position.offsetNode, offset: position.offset };
  const range = doc.caretRangeFromPoint?.(x, y);
  return range ? { node: range.startContainer, offset: range.startOffset } : null;
}

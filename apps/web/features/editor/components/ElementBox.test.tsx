import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { PageElement } from "@/lib/core";
import { viewportFor } from "@/lib/coords";
import { a4, image, text } from "@/test/fixtures";
import { ElementBox } from "./ElementBox";

const viewport = viewportFor(a4, 1); // A4 at 100%: 1 CSS px = 1 point

function setup(element: PageElement = image, selected = false) {
  const onSelect = vi.fn();
  const onChange = vi.fn();
  const onEdit = element.type === "text" ? vi.fn() : undefined;
  render(
    <ElementBox
      element={element}
      viewport={viewport}
      selected={selected}
      onSelect={onSelect}
      onChange={onChange}
      onEdit={onEdit}
    />,
  );
  return { box: screen.getByTestId(`element-box-${element.id}`), onSelect, onChange, onEdit };
}

/** Press on `target`, move by (dx, dy) in two steps, release. */
function drag(target: Element, box: Element, dx: number, dy: number) {
  fireEvent.pointerDown(target, { button: 0, pointerId: 1, clientX: 0, clientY: 0 });
  fireEvent.pointerMove(box, { pointerId: 1, clientX: dx / 2, clientY: dy / 2 });
  fireEvent.pointerMove(box, { pointerId: 1, clientX: dx, clientY: dy });
  fireEvent.pointerUp(box, { pointerId: 1, clientX: dx, clientY: dy });
}

describe("ElementBox", () => {
  it("sits over the element on the page", () => {
    const { box } = setup();
    // PDF (50, 400) 200×150 on A4 → screen top = 842 − 400 − 150 = 292
    expect(box).toHaveStyle({ left: "50px", top: "292px", width: "200px", height: "150px" });
  });

  it("a click selects without editing", () => {
    const { box, onSelect, onChange } = setup();
    fireEvent.pointerDown(box, { button: 0, pointerId: 1, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(box, { pointerId: 1, clientX: 1, clientY: 1 }); // a tiny jitter is still a click
    fireEvent.pointerUp(box, { pointerId: 1 });
    expect(onSelect).toHaveBeenCalledOnce();
    expect(onChange).not.toHaveBeenCalled();
  });

  it("ignores the right mouse button", () => {
    const { box, onSelect } = setup();
    fireEvent.pointerDown(box, { button: 2, pointerId: 1 });
    expect(onSelect).not.toHaveBeenCalled();
  });

  it("moves an image by dragging and reports the new PDF bbox", () => {
    const { box, onChange } = setup();
    drag(box, box, 100, 50); // right 100, down 50 on screen = down 50 in PDF space
    expect(onChange).toHaveBeenCalledWith({ x: 150, y: 350, width: 200, height: 150 });
  });

  it("follows the pointer while dragging", () => {
    const { box } = setup();
    fireEvent.pointerDown(box, { button: 0, pointerId: 1, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(box, { pointerId: 1, clientX: 30, clientY: 20 });
    expect(box).toHaveStyle({ left: "80px", top: "312px" });
  });

  it("shows four resize handles only when selected", () => {
    setup(image, false);
    expect(screen.queryByTestId("resize-handle-p0-img0-se")).not.toBeInTheDocument();
    setup({ ...image, id: "p0-img1" }, true);
    for (const corner of ["nw", "ne", "sw", "se"]) {
      expect(screen.getByTestId(`resize-handle-p0-img1-${corner}`)).toBeInTheDocument();
    }
  });

  it("resizes from the bottom-right corner keeping the ratio", () => {
    const { box, onChange } = setup(image, true);
    drag(screen.getByTestId("resize-handle-p0-img0-se"), box, 100, 0); // 200×150 → 300×225
    // Top-left stays at PDF (50, 550) → new y = 550 − 225
    expect(onChange).toHaveBeenCalledWith({ x: 50, y: 325, width: 300, height: 225 });
  });

  it("resizes from the top-left corner, keeping the bottom-right corner", () => {
    const { box, onChange } = setup(image, true);
    drag(screen.getByTestId("resize-handle-p0-img0-nw"), box, -40, 0); // ×1.2 → 240×180
    expect(onChange).toHaveBeenCalledWith({ x: 10, y: 400, width: 240, height: 180 });
  });

  it("text can be selected but not moved", () => {
    const { box, onSelect, onChange } = setup(text, true);
    drag(box, box, 100, 50);
    expect(onSelect).toHaveBeenCalled();
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.queryByTestId("resize-handle-p0-txt0-se")).not.toBeInTheDocument();
  });

  it("a click on a text line starts editing where it was clicked; a drag does not", () => {
    const { box, onEdit } = setup(text);
    box.getBoundingClientRect = () => ({ left: 72, top: 69, width: 104, height: 17 }) as DOMRect;
    fireEvent.pointerDown(box, { button: 0, pointerId: 1, clientX: 100, clientY: 75 });
    fireEvent.pointerUp(box, { pointerId: 1, clientX: 101, clientY: 75 });
    expect(onEdit).toHaveBeenCalledExactlyOnceWith({ x: 29, y: 6 });

    drag(box, box, 100, 50);
    expect(onEdit).toHaveBeenCalledTimes(1);
  });

  it("Enter on a focused text line starts editing with the caret at the end", () => {
    const { box, onEdit } = setup(text);
    fireEvent.keyDown(box, { key: "Enter" });
    expect(onEdit).toHaveBeenCalledWith(null);
    expect(box).toHaveAttribute("title", "Click to edit");
  });

  it("images can't be edited as text", () => {
    const { box } = setup(image);
    expect(box).not.toHaveAttribute("title");
  });
});

import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { useEditor } from "@/store";
import { a4, image, openDocument, text } from "@/test/fixtures";
import { ElementOverlay } from "./ElementOverlay";

describe("ElementOverlay", () => {
  it("draws a box for every element", () => {
    openDocument([image, text]);
    render(<ElementOverlay page={a4} scale={1} />);
    expect(screen.getByTestId("element-box-p0-img0")).toBeInTheDocument();
    expect(screen.getByTestId("element-box-p0-txt0")).toBeInTheDocument();
  });

  it("draws boxes at their edited positions and zoom", () => {
    openDocument([image]);
    useEditor.getState().addEdit({
      type: "transformImage",
      elementId: "p0-img0",
      bbox: { x: 100, y: 400, width: 200, height: 150 },
    });
    render(<ElementOverlay page={a4} scale={2} />);
    expect(screen.getByTestId("element-box-p0-img0")).toHaveStyle({ left: "200px", width: "400px" });
  });

  it("selects an element when clicked", () => {
    openDocument([image]);
    render(<ElementOverlay page={a4} scale={1} />);
    const box = screen.getByTestId("element-box-p0-img0");
    fireEvent.pointerDown(box, { button: 0, pointerId: 1 });
    fireEvent.pointerUp(box, { pointerId: 1 });
    expect(useEditor.getState().selectedId).toBe("p0-img0");
  });

  it("turns a drag into an edit", () => {
    openDocument([image]);
    render(<ElementOverlay page={a4} scale={1} />);
    const box = screen.getByTestId("element-box-p0-img0");
    fireEvent.pointerDown(box, { button: 0, pointerId: 1, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(box, { pointerId: 1, clientX: 100, clientY: 50 });
    fireEvent.pointerUp(box, { pointerId: 1 });
    expect(useEditor.getState().edits).toEqual([
      { type: "transformImage", elementId: "p0-img0", bbox: { x: 150, y: 350, width: 200, height: 150 } },
    ]);
  });
});

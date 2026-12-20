import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { useEditor } from "@/store";
import { a4, image, openDocument, text } from "@/test/fixtures";
import { ElementOverlay } from "./ElementOverlay";

vi.mock("../lib/textMetrics", () => ({ measureLine: () => null }));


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

  /** A click (press + release on the spot) on a box. */
  function click(box: Element) {
    fireEvent.pointerDown(box, { button: 0, pointerId: 1, clientX: 5, clientY: 5 });
    fireEvent.pointerUp(box, { pointerId: 1, clientX: 5, clientY: 5 });
  }

  it("click a text line, type, Enter → an editText edit; the editor stays until the page shows it", async () => {
    openDocument([text]);
    render(<ElementOverlay page={a4} scale={1} />);
    click(screen.getByTestId("element-box-p0-txt0"));
    expect(useEditor.getState().editing).toMatchObject({ id: "p0-txt0", phase: "opening", dirty: false });

    const editor = screen.getByRole("textbox", { name: "Edit text" });
    await userEvent.type(editor, "!");
    expect(useEditor.getState().editing).toMatchObject({ dirty: true });
    act(() => useEditor.getState().editingPhase("p0-txt0", "open")); // the preview is drawn
    await userEvent.type(editor, "{Enter}");
    expect(useEditor.getState().edits).toEqual([
      { type: "editText", elementId: "p0-txt0", spans: [{ text: "Image fixture!", style: 0 }] },
    ]);
    expect(useEditor.getState().editing).toMatchObject({ phase: "closing" });
    expect(editor).toHaveTextContent("Image fixture!");

    act(() => useEditor.getState().finishEditing("p0-txt0")); // the preview shows the result
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    expect(screen.getByTestId("element-box-p0-txt0")).toBeInTheDocument();
  });

  it("leaving the text unchanged adds no edit", async () => {
    openDocument([text]);
    render(<ElementOverlay page={a4} scale={1} />);
    click(screen.getByTestId("element-box-p0-txt0"));
    await userEvent.type(screen.getByRole("textbox"), "{Enter}");
    expect(useEditor.getState().edits).toEqual([]);
    expect(useEditor.getState().editing).toBeNull(); // nothing changed → gone at once
    expect(screen.getByTestId("element-box-p0-txt0")).toBeInTheDocument();
  });
});

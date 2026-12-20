import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { useEditor } from "@/store";
import { image, openDocument, text } from "@/test/fixtures";
import { ElementList } from "./ElementList";

describe("ElementList", () => {
  it("says so when nothing was found", () => {
    openDocument([]);
    render(<ElementList />);
    expect(screen.getByText("No text or images found on this page.")).toBeInTheDocument();
    expect(screen.queryByTestId("element-list")).not.toBeInTheDocument();
  });

  it("lists the elements of the current page", () => {
    openDocument([image]);
    render(<ElementList />);
    expect(screen.getByRole("heading", { name: "Elements on page 1" })).toBeInTheDocument();
    expect(screen.getByTestId("element-list")).toHaveTextContent("image p0-img0 @ (50, 400) 200×150");
  });

  it("shows the text of text lines, positions rounded to one decimal", () => {
    openDocument([text, image]);
    render(<ElementList />);
    const items = screen.getAllByRole("listitem");
    expect(items[0]).toHaveTextContent("text p0-txt0 “Image fixture” @ (72, 756.3) 104×16.6");
    expect(items[1]).toHaveTextContent("image p0-img0 @ (50, 400) 200×150");
  });

  it("shows positions after edits", () => {
    openDocument([image]);
    useEditor.getState().addEdit({
      type: "transformImage",
      elementId: "p0-img0",
      bbox: { x: 150, y: 350, width: 100, height: 75 },
    });
    render(<ElementList />);
    expect(screen.getByTestId("element-list")).toHaveTextContent("image p0-img0 @ (150, 350) 100×75");
  });
});

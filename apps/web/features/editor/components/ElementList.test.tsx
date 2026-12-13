import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { useEditor } from "@/store";
import { image, openDocument } from "@/test/fixtures";
import { ElementList } from "./ElementList";

describe("ElementList", () => {
  it("says so when nothing was found", () => {
    openDocument([]);
    render(<ElementList />);
    expect(screen.getByText(/None found yet/)).toBeInTheDocument();
    expect(screen.queryByTestId("element-list")).not.toBeInTheDocument();
  });

  it("lists the elements of the current page", () => {
    openDocument([image]);
    render(<ElementList />);
    expect(screen.getByRole("heading", { name: "Elements on page 1" })).toBeInTheDocument();
    expect(screen.getByTestId("element-list")).toHaveTextContent("image p0-img0 @ (50, 400) 200×150");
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

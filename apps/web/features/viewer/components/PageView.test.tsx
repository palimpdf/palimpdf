import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { a4, sideways } from "@/test/fixtures";
import { PageView } from "./PageView";

describe("PageView", () => {
  it("has the size of the page at the given zoom", () => {
    render(<PageView page={a4} scale={2} />);
    expect(screen.getByTestId("page-view")).toHaveStyle({ width: "1190px", height: "1684px" });
  });

  it("swaps width and height for pages rotated by 90°", () => {
    render(<PageView page={sideways} scale={1} />);
    const view = screen.getByTestId("page-view");
    expect(view).toHaveStyle({ width: "842px", height: "595px" });
    expect(view).toHaveAttribute("data-rotation", "90");
  });

  it("contains the page canvas and whatever is drawn on top", () => {
    render(
      <PageView page={a4} scale={1}>
        <p>overlay</p>
      </PageView>,
    );
    expect(screen.getByTestId("page-canvas")).toBeInTheDocument();
    expect(screen.getByText("overlay")).toBeInTheDocument();
  });
});

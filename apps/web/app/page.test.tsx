import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import Home from "./page";

describe("Home page", () => {
  it("shows the editor's open screen", () => {
    render(<Home />);
    expect(screen.getByRole("heading", { name: "PDF Editor" })).toBeInTheDocument();
    expect(screen.getByText(/never uploaded/)).toBeInTheDocument();
  });
});

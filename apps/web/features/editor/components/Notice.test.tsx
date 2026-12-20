import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { useEditor } from "@/store";
import { Notice } from "./Notice";

describe("Notice", () => {
  it("shows nothing without a notice", () => {
    const { container } = render(<Notice />);
    expect(container).toBeEmptyDOMElement();
  });

  it("explains a failed save with its code", () => {
    useEditor.getState().showError("save", "INVALID_EDIT");
    render(<Notice />);
    expect(screen.getByRole("alert")).toHaveTextContent("Could not save the PDF. (INVALID_EDIT)");
  });

  it("explains a failed preview", () => {
    useEditor.getState().showError("preview", "WRITE_FAILED");
    render(<Notice />);
    expect(screen.getByRole("alert")).toHaveTextContent(/Could not update the preview/);
  });

  it("tells how to fix text no font can show", () => {
    useEditor.getState().showError("preview", "UNSUPPORTED_TEXT");
    render(<Notice />);
    expect(screen.getByRole("alert")).toHaveTextContent(/Undo the last edit/);
  });

  it("can be dismissed", async () => {
    useEditor.getState().showError("save", "X");
    render(<Notice />);
    await userEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});

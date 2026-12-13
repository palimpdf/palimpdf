import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Button } from "./Button";

describe("Button", () => {
  it("renders its content as a non-submitting button", () => {
    render(<Button>Undo</Button>);
    const button = screen.getByRole("button", { name: "Undo" });
    expect(button).toHaveAttribute("type", "button");
  });

  it("calls onClick", async () => {
    const onClick = vi.fn();
    render(<Button onClick={onClick}>Undo</Button>);
    await userEvent.click(screen.getByRole("button"));
    expect(onClick).toHaveBeenCalledOnce();
  });

  it("does not react when disabled", async () => {
    const onClick = vi.fn();
    render(
      <Button onClick={onClick} disabled>
        Undo
      </Button>,
    );
    await userEvent.click(screen.getByRole("button"));
    expect(screen.getByRole("button")).toBeDisabled();
    expect(onClick).not.toHaveBeenCalled();
  });

  it("uses the accent colour for the primary variant", () => {
    render(<Button variant="primary">Save</Button>);
    expect(screen.getByRole("button")).toHaveClass("bg-accent");
  });

  it("passes other props through", () => {
    render(
      <Button data-testid="x" aria-label="Zoom in" className="extra">
        +
      </Button>,
    );
    const button = screen.getByTestId("x");
    expect(button).toHaveAccessibleName("Zoom in");
    expect(button).toHaveClass("extra");
  });
});

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { logger } from "@/lib/logger";
import ErrorPage from "./error";

vi.mock("@/lib/logger", () => ({ logger: { error: vi.fn(), warn: vi.fn(), info: vi.fn() } }));

describe("ErrorPage (route error boundary)", () => {
  beforeEach(() => vi.clearAllMocks());

  it("logs the crash with its digest", () => {
    const error = Object.assign(new Error("render failed"), { digest: "abc123" });
    render(<ErrorPage error={error} retry={vi.fn()} />);
    expect(logger.error).toHaveBeenCalledWith("UI_CRASH", { digest: "abc123" }, error);
  });

  it("copes with thrown values that are not Errors", () => {
    render(<ErrorPage error="just a string" retry={vi.fn()} />);
    expect(logger.error).toHaveBeenCalledWith("UI_CRASH", { digest: undefined }, "just a string");
    expect(screen.getByRole("heading", { name: "Something went wrong" })).toBeInTheDocument();
  });

  it("lets the user try again", async () => {
    const retry = vi.fn();
    render(<ErrorPage error={new Error("x")} retry={retry} />);
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(retry).toHaveBeenCalledOnce();
  });
});

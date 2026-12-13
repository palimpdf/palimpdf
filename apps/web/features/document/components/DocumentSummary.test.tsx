import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { useEditor } from "@/store";
import { info, openDocument } from "@/test/fixtures";
import { DocumentSummary } from "./DocumentSummary";

describe("DocumentSummary", () => {
  it("renders nothing without a document", () => {
    const { container } = render(<DocumentSummary />);
    expect(container).toBeEmptyDOMElement();
  });

  it("shows version, page count and producer", () => {
    openDocument();
    render(<DocumentSummary />);
    expect(screen.getByTestId("pdf-version")).toHaveTextContent("1.7");
    expect(screen.getByTestId("page-count")).toHaveTextContent("1");
    expect(screen.getByTestId("producer")).toHaveTextContent("pdf-editor test fixture");
  });

  it("says 'unknown' when the PDF has no producer", () => {
    useEditor.getState().documentLoaded({ ...info, producer: null }, [], []);
    render(<DocumentSummary />);
    expect(screen.getByTestId("producer")).toHaveTextContent("unknown");
  });
});

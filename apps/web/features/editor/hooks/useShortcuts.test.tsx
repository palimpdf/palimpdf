import { renderHook } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import type { Edit } from "@/lib/core";
import { useEditor } from "@/store";
import { useShortcuts } from "./useShortcuts";

const move: Edit = { type: "transformImage", elementId: "p0-img0", bbox: { x: 1, y: 1, width: 10, height: 10 } };

describe("useShortcuts", () => {
  it("Ctrl+Z undoes, Ctrl+Shift+Z and Ctrl+Y redo", async () => {
    useEditor.getState().addEdit(move);
    renderHook(() => useShortcuts());

    await userEvent.keyboard("{Control>}z{/Control}");
    expect(useEditor.getState().edits).toEqual([]);

    await userEvent.keyboard("{Control>}{Shift>}z{/Shift}{/Control}");
    expect(useEditor.getState().edits).toEqual([move]);

    await userEvent.keyboard("{Control>}z{/Control}");
    await userEvent.keyboard("{Control>}y{/Control}");
    expect(useEditor.getState().edits).toEqual([move]);
  });

  it("⌘+Z works on macOS", async () => {
    useEditor.getState().addEdit(move);
    renderHook(() => useShortcuts());
    await userEvent.keyboard("{Meta>}z{/Meta}");
    expect(useEditor.getState().edits).toEqual([]);
  });

  it("Escape deselects", async () => {
    useEditor.getState().select("p0-img0");
    renderHook(() => useShortcuts());
    await userEvent.keyboard("{Escape}");
    expect(useEditor.getState().selectedId).toBeNull();
  });

  it("leaves keys alone while the user types in a field", async () => {
    useEditor.getState().addEdit(move);
    renderHook(() => useShortcuts());
    const input = document.createElement("input");
    document.body.append(input);
    input.focus();

    await userEvent.keyboard("{Control>}z{/Control}");
    expect(useEditor.getState().edits).toEqual([move]);
    input.remove();
  });

  it("stops listening when unmounted", async () => {
    useEditor.getState().addEdit(move);
    const { unmount } = renderHook(() => useShortcuts());
    unmount();
    await userEvent.keyboard("{Control>}z{/Control}");
    expect(useEditor.getState().edits).toEqual([move]);
  });
});

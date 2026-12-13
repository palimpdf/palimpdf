// Runs before every component test (jsdom).
import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";
import { useEditor } from "@/store";

// Unmount everything rendered by the previous test.
afterEach(() => cleanup());

// The editor store is a global singleton — give every test a fresh one.
const initialState = useEditor.getState();
afterEach(() => useEditor.setState(initialState, true));

// jsdom has no pointer capture; ElementBox uses it while dragging.
Element.prototype.setPointerCapture ??= vi.fn();
Element.prototype.releasePointerCapture ??= vi.fn();
Element.prototype.hasPointerCapture ??= vi.fn(() => false);

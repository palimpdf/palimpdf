"use client";

import { DocumentSummary, OpenDocument } from "@/features/document";
import { PageView } from "@/features/viewer";
import { useEditor } from "@/store";
import { useLivePreview } from "../hooks/useLivePreview";
import { useShortcuts } from "../hooks/useShortcuts";
import { ElementList } from "./ElementList";
import { ElementOverlay } from "./ElementOverlay";
import { Notice } from "./Notice";
import { Toolbar } from "./Toolbar";

/** Top-level editor layout: open screen until a document is ready, then toolbar + page + side panel. */
export function EditorShell() {
  const status = useEditor((s) => s.status);
  const page = useEditor((s) => s.pages[s.currentPage]);
  const zoom = useEditor((s) => s.zoom);
  useLivePreview();
  useShortcuts();

  if (status !== "ready" || !page) {
    return (
      <div className="mx-auto max-w-xl px-4 py-16">
        <h1 className="text-3xl font-semibold tracking-tight">PDF Editor</h1>
        <p className="mt-2 text-muted">Your file is processed locally in your browser and is never uploaded.</p>
        <div className="mt-8">
          <OpenDocument />
        </div>
      </div>
    );
  }

  return (
    <div className="flex h-screen flex-col">
      <Toolbar />
      <Notice />
      <div className="flex min-h-0 flex-1">
        <main className="flex-1 overflow-auto bg-ink/5 p-8">
          <div className="flex min-w-max justify-center">
            <PageView page={page} scale={zoom}>
              <ElementOverlay page={page} scale={zoom} />
            </PageView>
          </div>
        </main>
        <aside className="w-80 shrink-0 space-y-6 overflow-auto border-l border-ink/10 p-6">
          <DocumentSummary />
          <ElementList />
        </aside>
      </div>
    </div>
  );
}

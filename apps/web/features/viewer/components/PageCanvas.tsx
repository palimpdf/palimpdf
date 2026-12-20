"use client";

import type { RenderTask } from "pdfjs-dist";
import { useEffect, useRef, useState } from "react";
import { logger } from "@/lib/logger";
import { markDrawn, usePdfJsDocument } from "../lib/pdfjs";

// Draws one page with pdf.js into a <canvas>.
//
// The canvas fills the page box from PageView, whose size already matches the page
// (our Rust geometry). pdf.js computes the same size from the page's CropBox and
// /Rotate, so the overlay boxes line up with the drawing.
//
// Redraws when the page, the zoom or the pdf.js document changes (e.g. the preview
// after an edit). `data-rendered` is "true" when drawing finished — e2e tests wait for it.
//
// Double-buffered: pdf.js draws into an off-screen canvas, which is copied onto the
// visible one in a single step. Resizing a canvas clears it, so drawing straight into
// the visible canvas would flash an empty page on every preview update.
export function PageCanvas({ pageIndex, scale }: { pageIndex: number; scale: number }) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [rendered, setRendered] = useState(false);
  const doc = usePdfJsDocument();

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!doc || !canvas) return;

    let task: RenderTask | null = null;
    let cancelled = false;
    setRendered(false);

    // Arrow function (not `function draw()`), so TypeScript keeps knowing that
    // `doc` and `canvas` are not null inside it.
    const draw = async () => {
      const page = await doc.getPage(pageIndex + 1); // pdf.js pages are 1-based
      if (cancelled) return;

      // Sharp on HiDPI screens: more canvas pixels than CSS pixels.
      const viewport = page.getViewport({ scale });
      const ratio = window.devicePixelRatio || 1;
      const offscreen = document.createElement("canvas");
      offscreen.width = Math.floor(viewport.width * ratio);
      offscreen.height = Math.floor(viewport.height * ratio);

      task = page.render({
        canvas: offscreen,
        viewport,
        transform: [ratio, 0, 0, ratio, 0, 0],
      });
      await task.promise;
      if (cancelled) return;

      canvas.width = offscreen.width;
      canvas.height = offscreen.height;
      canvas.getContext("2d")?.drawImage(offscreen, 0, 0);
      setRendered(true);
      markDrawn(doc);
    };

    draw().catch((err) => {
      // Cancelled by us, or the document was replaced meanwhile — not an error.
      if (cancelled || err?.name === "RenderingCancelledException") return;
      logger.error("PAGE_RENDER_FAILED", { page: pageIndex }, err);
    });

    // Zoom / page change / new document / unmount: stop the drawing that is still running.
    return () => {
      cancelled = true;
      task?.cancel();
    };
  }, [doc, pageIndex, scale]);

  return (
    <canvas
      ref={canvasRef}
      data-testid="page-canvas"
      data-rendered={rendered}
      className="absolute inset-0 h-full w-full"
    />
  );
}

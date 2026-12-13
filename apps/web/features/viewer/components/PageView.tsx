"use client";

import type { ReactNode } from "react";
import type { PageInfo } from "@/lib/core";
import { displaySize, viewportFor } from "@/lib/coords";
import { PageCanvas } from "./PageCanvas";

// Feature: page rendering. The box has the real size and rotation of the PDF page;
// pdf.js draws into it, and `children` (the element overlay) sit on top.
export function PageView({ page, scale, children }: { page: PageInfo; scale: number; children?: ReactNode }) {
  const { width, height } = displaySize(viewportFor(page, scale));

  return (
    <div
      data-testid="page-view"
      data-rotation={page.rotation}
      className="relative shrink-0 bg-white shadow ring-1 ring-ink/10"
      style={{ width, height }}
    >
      <PageCanvas pageIndex={page.index} scale={scale} />
      {children}
    </div>
  );
}

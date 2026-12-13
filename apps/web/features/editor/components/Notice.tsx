"use client";

import { Button } from "@/components/ui/Button";
import { type Notice as NoticeData, useEditor } from "@/store";

const MESSAGES: Record<NoticeData["action"], string> = {
  save: "Could not save the PDF.",
  preview: "Could not update the preview — what you see may be out of date.",
};

/** Shows the latest failure the user must know about (it is logged as well). */
export function Notice() {
  const notice = useEditor((s) => s.notice);
  const dismiss = useEditor((s) => s.dismissNotice);
  if (!notice) return null;

  return (
    <div
      role="alert"
      className="flex items-center gap-3 border-b border-danger/20 bg-danger/10 px-4 py-2 text-sm text-danger"
    >
      <span>
        {MESSAGES[notice.action]} <span className="font-mono text-xs">({notice.code})</span>
      </span>
      <Button className="ml-auto" onClick={() => dismiss()}>
        Dismiss
      </Button>
    </div>
  );
}

"use client";

import { Button } from "@/components/ui/Button";
import { type Notice as NoticeData, useEditor } from "@/store";

const MESSAGES: Record<NoticeData["action"], string> = {
  save: "Could not save the PDF.",
  preview: "Could not update the preview — what you see may be out of date.",
};

/** Extra help for errors the user can fix themselves, by stable code. */
const HINTS: Record<string, string> = {
  UNSUPPORTED_TEXT:
    "The new text has a character no available font can show (Latin, Greek and Cyrillic work). Undo the last edit with Ctrl+Z.",
};

/** Shows the latest failure the user must know about (it is logged as well). */
export function Notice() {
  const notice = useEditor((s) => s.notice);
  const dismiss = useEditor((s) => s.dismissNotice);
  if (!notice) return null;

  return (
    <div
      role="alert"
      data-testid="notice"
      className="flex items-center gap-3 border-b border-danger/20 bg-danger/10 px-4 py-2 text-sm text-danger"
    >
      <span>
        {MESSAGES[notice.action]} <span className="font-mono text-xs">({notice.code})</span>
        {HINTS[notice.code] && <span className="block">{HINTS[notice.code]}</span>}
      </span>
      <Button className="ml-auto" onClick={() => dismiss()}>
        Dismiss
      </Button>
    </div>
  );
}

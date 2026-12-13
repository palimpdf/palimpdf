import type { Metadata } from "next";
import type { ReactNode } from "react";
import { GlobalErrorHandlers } from "@/components/GlobalErrorHandlers";
import "./globals.css";

export const metadata: Metadata = {
  title: "PDF Editor",
  description: "Edit PDFs privately — everything happens in your browser.",
};

// Privacy guarantee enforced by the browser: the page may only connect to its own origin.
// Only in production builds — `next dev` needs eval for hot reload.
// When the log manager exists, add its URL to connect-src (and nothing else).
const CSP = [
  "default-src 'self'",
  "script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'",
  "style-src 'self' 'unsafe-inline'",
  "img-src 'self' blob: data:",
  "worker-src 'self' blob:",
  "connect-src 'self'",
  "object-src 'none'",
  "base-uri 'self'",
].join("; ");

export default function RootLayout({ children }: { children: ReactNode }) {
  return (
    <html lang="en">
      <head>
        {process.env.NODE_ENV === "production" && (
          <meta httpEquiv="Content-Security-Policy" content={CSP} />
        )}
      </head>
      <body>
        <GlobalErrorHandlers />
        {children}
      </body>
    </html>
  );
}

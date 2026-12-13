import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  // Fully static site: no server, the PDF never leaves the browser.
  output: "export",
  reactStrictMode: true,
  images: { unoptimized: true },
};

export default nextConfig;

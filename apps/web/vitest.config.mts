import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

// Two kinds of tests (UI flows across the whole app are covered by Playwright in /e2e):
//  - logic:      *.test.ts   — pure functions, store; runs in Node (fast)
//  - components: *.test.tsx  — React components with React Testing Library; runs in jsdom
export default defineConfig({
  resolve: {
    alias: { "@": fileURLToPath(new URL("./", import.meta.url)) },
  },
  test: {
    exclude: ["node_modules", ".next", "out"],
    projects: [
      {
        extends: true,
        test: {
          name: "logic",
          include: ["**/*.test.ts"],
          environment: "node",
        },
      },
      {
        extends: true,
        test: {
          name: "components",
          include: ["**/*.test.tsx"],
          environment: "jsdom",
          setupFiles: ["./test/setup-dom.ts"],
        },
      },
    ],
  },
});

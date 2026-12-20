import { expect, type Page, test } from "@playwright/test";
import path from "node:path";

const fixture = (name: string) => path.join(import.meta.dirname, "..", "..", "fixtures", "pdfs", name);

test("opens a PDF and shows its info", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("file-input").setInputFiles(fixture("hello.pdf"));

  await expect(page.getByTestId("page-count")).toHaveText("1");
  await expect(page.getByTestId("pdf-version")).toHaveText("1.7");
  await expect(page.getByTestId("producer")).toHaveText("pdf-editor test fixture");
});

test("shows a stable error code for a broken file", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("file-input").setInputFiles({
    name: "broken.pdf",
    mimeType: "application/pdf",
    buffer: Buffer.from("not really a pdf"),
  });

  await expect(page.getByTestId("error")).toContainText("PARSE_FAILED");
});

// The core promise of the app: the document never leaves the browser.
test("never sends requests to another origin", async ({ page, baseURL }) => {
  const foreign: string[] = [];
  page.on("request", (req) => {
    const url = new URL(req.url());
    if (!["blob:", "data:"].includes(url.protocol) && url.origin !== new URL(baseURL!).origin) {
      foreign.push(req.url());
    }
  });

  await page.goto("/");
  await page.getByTestId("file-input").setInputFiles(fixture("hello.pdf"));
  await expect(page.getByTestId("page-count")).toHaveText("1");

  expect(foreign).toEqual([]);
});

test("lists images found by the core", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("file-input").setInputFiles(fixture("image.pdf"));

  await expect(page.getByTestId("element-list")).toContainText("image p0-img0 @ (50, 400) 200×150");
});

test("lists text lines found by the core", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("file-input").setInputFiles(fixture("chrome-polish.pdf"));

  const list = page.getByTestId("element-list");
  await expect(list).toContainText("“Faktura nr 12/2026”");
  await expect(list).toContainText("“Zażółć gęślą jaźń. ZAŻÓŁĆ GĘŚLĄ JAŹŃ.”");
  await expect(page.getByTestId("element-box-p0-txt0")).toBeVisible();
});

test("draws element boxes at the right place on the page", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("file-input").setInputFiles(fixture("image.pdf"));

  const pageBox = await page.getByTestId("page-view").boundingBox();
  const imageBox = await page.getByTestId("element-box-p0-img0").boundingBox();
  // A4 at 100% zoom; image at (50, 400) 200×150 in PDF space → top = 842 - 400 - 150.
  expect(pageBox).toMatchObject({ width: 595, height: 842 });
  expect(imageBox!.x - pageBox!.x).toBeCloseTo(50);
  expect(imageBox!.y - pageBox!.y).toBeCloseTo(292);
  expect(imageBox).toMatchObject({ width: 200, height: 150 });
});

test("shows rotated pages sideways", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("file-input").setInputFiles(fixture("geometry.pdf"));

  // Page 1: crop box 540×720, /Rotate 90 → displayed 720×540.
  const view = page.getByTestId("page-view");
  await expect(view).toHaveAttribute("data-rotation", "90");
  expect(await view.boundingBox()).toMatchObject({ width: 720, height: 540 });
});

test("renders the page with pdf.js", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("file-input").setInputFiles(fixture("image.pdf"));

  const canvas = page.getByTestId("page-canvas");
  await expect(canvas).toHaveAttribute("data-rendered", "true");

  // The fixture image is 2×2 pixels: red | green / blue | yellow, drawn at (50, 292) 200×150 on screen.
  // The centre of its top-left quarter must be red.
  const [r, g, b] = await canvas.evaluate((el: HTMLCanvasElement) => {
    const ratio = el.width / el.getBoundingClientRect().width;
    return Array.from(el.getContext("2d")!.getImageData(100 * ratio, 329 * ratio, 1, 1).data);
  });
  expect(r).toBeGreaterThan(200);
  expect(g).toBeLessThan(60);
  expect(b).toBeLessThan(60);
});

test("moves an image by dragging, then saves the edited PDF", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("file-input").setInputFiles(fixture("image.pdf"));
  await expect(page.getByTestId("page-canvas")).toHaveAttribute("data-rendered", "true");

  const box = page.getByTestId("element-box-p0-img0");
  const start = (await box.boundingBox())!;
  // Drag by (+100, +50) screen px at 100% zoom = (+100, −50) in PDF space (y goes up in PDF).
  await page.mouse.move(start.x + 20, start.y + 20);
  await page.mouse.down();
  await page.mouse.move(start.x + 70, start.y + 45, { steps: 5 });
  await page.mouse.move(start.x + 120, start.y + 70, { steps: 5 });
  await page.mouse.up();

  await expect(page.getByTestId("element-list")).toContainText("image p0-img0 @ (150, 350) 200×150");
  const moved = (await box.boundingBox())!;
  expect(moved.x - start.x).toBeCloseTo(100);
  expect(moved.y - start.y).toBeCloseTo(50);

  // Save → the file is created locally and downloaded.
  const downloadPromise = page.waitForEvent("download");
  await page.getByTestId("save-button").click();
  const download = await downloadPromise;
  expect(download.suggestedFilename()).toBe("edited.pdf");
  const saved = await download.path();

  // Open the saved file: the core finds the image at its new place.
  await page.getByRole("button", { name: "Close" }).click();
  await page.getByTestId("file-input").setInputFiles(saved);
  await expect(page.getByTestId("element-list")).toContainText("image p0-img0 @ (150, 350) 200×150");
});

/** Drag a resize handle of the image by (dx, dy) screen px. */
async function dragHandle(page: Page, corner: "nw" | "ne" | "sw" | "se", dx: number, dy: number) {
  const handle = (await page.getByTestId(`resize-handle-p0-img0-${corner}`).boundingBox())!;
  const x = handle.x + handle.width / 2;
  const y = handle.y + handle.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + dx, y + dy, { steps: 10 });
  await page.mouse.up();
}

test("resizes an image from its bottom-right corner, keeping the ratio", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("file-input").setInputFiles(fixture("image.pdf"));
  await page.getByTestId("element-box-p0-img0").click();

  await dragHandle(page, "se", 100, 10);

  // 200×150 → width +100 px → 300×225; top-left stays, so in PDF space y = 550 − 225.
  await expect(page.getByTestId("element-list")).toContainText("image p0-img0 @ (50, 325) 300×225");

  // Undo brings it back.
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByTestId("element-list")).toContainText("image p0-img0 @ (50, 400) 200×150");
});

test("resizes an image from its top-left corner, keeping the opposite corner in place", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("file-input").setInputFiles(fixture("image.pdf"));
  await page.getByTestId("element-box-p0-img0").click();

  // Pull the top-left corner 40 px left → ×1.2 → 240×180, bottom-right corner (250, 400) stays.
  await dragHandle(page, "nw", -40, 0);

  await expect(page.getByTestId("element-list")).toContainText("image p0-img0 @ (10, 400) 240×180");
});

test("edits a text line in place, then saves the edited PDF", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("file-input").setInputFiles(fixture("hello.pdf"));
  await expect(page.getByTestId("page-canvas")).toHaveAttribute("data-rendered", "true");

  await page.getByTestId("element-box-p0-txt0").click();
  const editor = page.getByRole("textbox", { name: "Edit text" });
  await expect(editor).toHaveText("Hello, PDF editor!");
  await editor.fill("Zażółć gęślą jaźń");
  await editor.press("Enter");

  await expect(page.getByTestId("element-list")).toContainText("“Zażółć gęślą jaźń”");
  // The live preview built fine. (Not getByRole("alert"): Next.js has an empty route announcer with that role.)
  await expect(page.getByTestId("notice")).toHaveCount(0);

  const downloadPromise = page.waitForEvent("download");
  await page.getByTestId("save-button").click();
  const saved = await (await downloadPromise).path();

  // Open the saved file: the core reads the new text back (embedded font + /ToUnicode).
  await page.getByRole("button", { name: "Close" }).click();
  await page.getByTestId("file-input").setInputFiles(saved);
  await expect(page.getByTestId("element-list")).toContainText("“Zażółć gęślą jaźń”");
  await expect(page.getByTestId("element-list")).not.toContainText("Hello, PDF editor!");
});

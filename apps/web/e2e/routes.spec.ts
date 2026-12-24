import { expect, type Page, test } from "@playwright/test";

// The host is stood in for: the handshake and the lists every screen reads
// first answer, the event socket opens and stays quiet, and anything else is
// "not found", which screens show as their own error state.
const FIXTURES: Record<string, unknown> = {
  "POST /api/protocol/handshake": {
    host: { version: 1, min_version: 1, capabilities: ["events", "inbox", "interface"] },
    granted: [],
    device_id: null,
  },
  "GET /api/repositories": [],
  "GET /api/chats": [],
  "GET /api/inbox": [],
};

const ROUTES = [
  "/",
  "/chat",
  "/work",
  "/scheduled",
  "/bots",
  "/playbooks",
  "/artifacts",
  "/reviewer",
  "/security",
  "/usage",
  "/settings/appearance",
];

async function standInForHost(page: Page) {
  await page.route("**/api/**", (route) => {
    const request = route.request();
    const key = `${request.method()} ${new URL(request.url()).pathname}`;
    if (key in FIXTURES) return route.fulfill({ json: FIXTURES[key] });
    return route.fulfill({ status: 404, json: { error: "not found", code: "not_found" } });
  });
  await page.routeWebSocket("**/ws**", () => {});
}

/** Uncaught exceptions and console errors, leaving out the browser's own notes on refused requests. */
function watchErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error" && !message.text().startsWith("Failed to load resource"))
      errors.push(message.text());
  });
  return errors;
}

for (const theme of ["light", "dark"] as const) {
  test.describe(`${theme} theme`, () => {
    for (const path of ROUTES) {
      test(`opens ${path}`, async ({ page }) => {
        await page.addInitScript((value) => localStorage.setItem("ingenious-theme", value), theme);
        await standInForHost(page);
        const errors = watchErrors(page);
        await page.goto(path);
        await expect(page.locator("#root")).not.toBeEmpty();
        await page.waitForLoadState("networkidle");
        expect(await page.evaluate(() => document.documentElement.dataset.theme ?? "light")).toBe(
          theme,
        );
        expect(errors).toEqual([]);
      });
    }
  });
}

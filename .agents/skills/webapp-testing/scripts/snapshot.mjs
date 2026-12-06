// Screenshot a page of the running web UI in light and dark themes at
// several widths, and report console errors and failed requests.
//
// Run from apps/web so Node resolves the installed Playwright:
//   cd apps/web && node ../../.agents/skills/webapp-testing/scripts/snapshot.mjs \
//     --url http://localhost:5173/ --out ../../output/scratchpad/ui
// Options: --url (required), --out (default ../../output/scratchpad/ui),
//          --widths 1440,1024,420, --wait <css selector to wait for>
import { mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { createRequire } from "node:module";

const require = createRequire(join(process.cwd(), "package.json"));
const { chromium } = require("playwright");

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, value, i, all) => {
    if (value.startsWith("--")) pairs.push([value.slice(2), all[i + 1]]);
    return pairs;
  }, []),
);
if (!args.url) {
  console.error("usage: snapshot.mjs --url <url> [--out dir] [--widths 1440,1024,420] [--wait selector]");
  process.exit(2);
}
const out = resolve(args.out ?? "../../output/scratchpad/ui");
const widths = (args.widths ?? "1440,1024,420").split(",").map(Number);
mkdirSync(out, { recursive: true });

const browser = await chromium.launch({ headless: true });
const problems = [];
try {
  for (const scheme of ["light", "dark"]) {
    for (const width of widths) {
      const page = await browser.newPage({ viewport: { width, height: 900 }, colorScheme: scheme });
      page.on("console", (m) => m.type() === "error" && problems.push(`[${scheme} ${width}] console: ${m.text()}`));
      page.on("pageerror", (e) => problems.push(`[${scheme} ${width}] page error: ${e.message}`));
      page.on("requestfailed", (r) => problems.push(`[${scheme} ${width}] request failed: ${r.url()}`));
      await page.goto(args.url, { waitUntil: "networkidle" });
      if (args.wait) await page.waitForSelector(args.wait);
      const file = join(out, `${scheme}-${width}.png`);
      await page.screenshot({ path: file, fullPage: true });
      console.log(`saved ${file}`);
      await page.close();
    }
  }
} finally {
  await browser.close();
}
console.log(problems.length ? problems.join("\n") : "no console errors or failed requests");
process.exit(problems.length ? 1 : 0);

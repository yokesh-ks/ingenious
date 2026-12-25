import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { PlatformProvider, usePlatform } from "./context";
import { fakePlatform } from "./fake";
import { webPlatform } from "./web";

function CopyButton() {
  const platform = usePlatform();
  return (
    <button type="button" onClick={() => void platform.copyText("abc")}>
      Copy
    </button>
  );
}

const src = join(import.meta.dirname, "..");
function files(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const path = join(dir, e.name);
    if (e.isDirectory())
      return ["platform", "test", "generated"].includes(e.name) ? [] : files(path);
    return /\.tsx?$/.test(e.name) && !/\.test\.tsx?$/.test(e.name) ? [path] : [];
  });
}

describe("platform", () => {
  it("gives views the injected answers", async () => {
    const fake = fakePlatform();
    render(
      <PlatformProvider platform={fake.platform}>
        <CopyButton />
      </PlatformProvider>,
    );
    await userEvent.click(screen.getByRole("button"));
    expect(fake.calls).toEqual([["copyText", "abc"]]);
  });

  it("says why a desktop feature is missing on the web", async () => {
    expect(await webPlatform.pickFolder()).toEqual({ available: false, reason: "not-on-web" });
    expect(webPlatform.openExternal("javascript:alert(1)")).toEqual({
      available: false,
      reason: "not-allowed",
    });
  });

  it("keeps browser and desktop APIs out of views", () => {
    const banned =
      /\bnavigator\.clipboard\b|\bnew Notification\b|\bwindow\.open\(|__INGENIOUS_DESKTOP__|@tauri-apps\//;
    const offenders = files(src)
      .filter((file) => banned.test(readFileSync(file, "utf8")))
      .map((file) => relative(src, file));
    expect(offenders).toEqual([]);
  });
});

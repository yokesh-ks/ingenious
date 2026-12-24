import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { HostProvider } from "@/host";
import { fakePlatform, PlatformProvider } from "@/platform";
import { fakeHost } from "@/test/fake-host";
import { parseDiff, splitRows } from "./diff-view";
import { DiffView } from "./diff-view";
import { Markdown } from "./markdown";

function wrap(children: ReactNode, routes = {}) {
  const host = fakeHost(routes);
  const fake = fakePlatform();
  render(
    <PlatformProvider platform={fake.platform}>
      <HostProvider client={host.client()}>{children}</HostProvider>
    </PlatformProvider>,
  );
  return { host, fake };
}

describe("Markdown", () => {
  it("renders tables, task lists, inline code and maths", () => {
    const { container } = render(
      <PlatformProvider platform={fakePlatform().platform}>
        <Markdown
          text={
            "| a | b |\n|---|---|\n| 1 | 2 |\n\n- [x] done\n\nUse `npm test`.\n\n$e^{i\\pi}+1=0$"
          }
        />
      </PlatformProvider>,
    );
    expect(screen.getByRole("table")).toHaveTextContent("a");
    expect(screen.getByRole("checkbox")).toBeChecked();
    expect(screen.getByText("npm test").tagName).toBe("CODE");
    expect(container.querySelector(".katex")).not.toBeNull();
  });

  it("never renders raw HTML or script links", () => {
    const { container } = render(
      <PlatformProvider platform={fakePlatform().platform}>
        <Markdown
          text={
            '<img src=x onerror="alert(1)"> <script>alert(2)</script>\n\n[click](javascript:alert(3))'
          }
        />
      </PlatformProvider>,
    );
    expect(container.querySelector("img, script")).toBeNull();
    expect(screen.queryByRole("link")).not.toBeInTheDocument();
    expect(screen.getByText("click")).toBeInTheDocument();
  });

  it("opens links outside the app", async () => {
    const { fake } = wrap(<Markdown text="See [the docs](https://example.com/docs)." />);
    const link = screen.getByRole("link", { name: "the docs" });
    expect(link).toHaveAttribute("target", "_blank");
    expect(link).toHaveAttribute("rel", "noopener noreferrer");
    await userEvent.click(link);
    expect(fake.calls).toContainEqual(["openExternal", "https://example.com/docs"]);
  });

  it("colours a code block through the host and copies it", async () => {
    const { host, fake } = wrap(<Markdown text={"```rust\nfn main() {}\n```"} />, {
      "POST /api/highlight": () => ({
        lines: [
          [
            { content: "fn", light: "#d73a49", dark: "#c678dd", italic: false, bold: true },
            {
              content: " main() {}",
              light: "#24292e",
              dark: "#dcdfe4",
              italic: false,
              bold: false,
            },
          ],
        ],
      }),
    });
    const keyword = await screen.findByText("fn");
    expect(keyword.style.getPropertyValue("--hl-light")).toBe("#d73a49");
    expect(keyword.style.getPropertyValue("--hl-dark")).toBe("#c678dd");
    expect(host.calls[0]?.body).toEqual({ code: "fn main() {}", lang: "rust" });
    await userEvent.click(screen.getByRole("button", { name: "Copy code" }));
    expect(fake.calls).toContainEqual(["copyText", "fn main() {}"]);
    expect(await screen.findByRole("button", { name: "Copied" })).toBeInTheDocument();
  });

  it("keeps a block plain when the host does not know the language", async () => {
    const { host } = wrap(<Markdown text={"```zzz\nodd code\n```"} />, {
      "POST /api/highlight": () => ({ lines: null }),
    });
    await waitFor(() => expect(host.calls).toHaveLength(1));
    expect(screen.getByText("odd code")).toBeInTheDocument();
  });

  it("shows a diff fence in the diff view", () => {
    wrap(<Markdown text={"```diff\n@@ -1,1 +1,1 @@\n-old\n+new\n```"} />);
    expect(screen.getByRole("radiogroup", { name: "Diff layout" })).toBeInTheDocument();
  });
});

const DIFF = "--- a/x\n+++ b/x\n@@ -3,3 +3,3 @@\n keep\n-gone\n+here\n tail\n";

describe("DiffView", () => {
  it("numbers lines on both sides", () => {
    expect(parseDiff(DIFF).map((l) => [l.kind, l.old, l.new])).toEqual([
      ["hunk", null, null],
      ["same", 3, 3],
      ["removed", 4, null],
      ["added", null, 4],
      ["same", 5, 5],
    ]);
  });

  it("lines up removed and added lines side by side", () => {
    const rows = splitRows(parseDiff(DIFF));
    expect(rows.map((r) => r.hunk ?? [r.left?.text ?? "", r.right?.text ?? ""])).toEqual([
      "@@ -3,3 +3,3 @@",
      ["keep", "keep"],
      ["gone", "here"],
      ["tail", "tail"],
    ]);
  });

  it("switches between inline and side by side", async () => {
    render(<DiffView diff={DIFF} />);
    const inline = screen.getByRole("table", { name: "Inline" });
    expect(within(inline).getAllByRole("row")).toHaveLength(5);
    await userEvent.click(screen.getByRole("radio", { name: "Side by side" }));
    const split = screen.getByRole("table", { name: "Side by side" });
    expect(within(split).getAllByRole("row")).toHaveLength(4);
  });
});

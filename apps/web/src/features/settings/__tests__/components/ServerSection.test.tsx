import { render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeFetch } from "@/test/fake-fetch";
import ServerSection from "../../components/ServerSection";

afterEach(() => vi.unstubAllGlobals());

/** The value shown under `label` in the server details. */
function detail(label: string) {
  const term = within(screen.getByLabelText("Server details")).getByText(label);
  return term.nextElementSibling?.textContent;
}

describe("ServerSection", () => {
  it("names the server's version, its data folder and the address the page is connected to", async () => {
    const fetch = fakeFetch({
      "GET /api/server": { version: "0.4.2", data_dir: "/home/me/.local/share/ingenious" },
    });
    render(<ServerSection />);

    expect(await screen.findByText("0.4.2")).toBeInTheDocument();
    expect(detail("Version")).toBe("0.4.2");
    expect(detail("Data folder")).toBe("/home/me/.local/share/ingenious");
    expect(detail("Address")).toBe(window.location.origin);
    // It asks the server alone, nothing about sessions or providers.
    expect(fetch.mock.calls.map(([url]) => String(url))).toEqual(["/api/server"]);
  });

  it("still shows the address, and says why, when the server's details cannot be loaded", async () => {
    fakeFetch({ "GET /api/server": () => ({ status: 500, body: { error: "boom" } }) });
    render(<ServerSection />);

    expect(await screen.findByRole("alert")).toHaveTextContent("boom");
    expect(detail("Address")).toBe(window.location.origin);
    expect(detail("Version")).toBe("Unknown");
  });
});

import { render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { PluginList } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import PluginsSection from "../../components/PluginsSection";

afterEach(() => vi.unstubAllGlobals());

const list: PluginList = {
  folder: "/home/a/.local/share/ingenious/plugins",
  plugins: [
    {
      id: "broken",
      name: "broken",
      description: "",
      path: "/home/a/.local/share/ingenious/plugins/broken",
      state: "failed",
      error: "plugin.json is not valid: expected value at line 1",
      tools: [],
      providers: [],
    },
    {
      id: "words",
      name: "Words",
      description: "Text helpers",
      path: "/home/a/.local/share/ingenious/plugins/words",
      state: "ready",
      error: null,
      tools: [
        {
          name: "count",
          offered_as: "plugin__words__count",
          description: "Count the words in a file",
        },
      ],
      providers: [{ id: "plugin__words__local", name: "Local models", models: ["Small", "Large"] }],
    },
  ],
};

describe("PluginsSection", () => {
  it("names the plugins folder and lists each plugin with its tools or its error", async () => {
    fakeFetch({ "GET /api/settings/plugins": list });
    render(<PluginsSection />);
    const plugins = await screen.findByRole("list", { name: "Plugins" });
    expect(screen.getByText(list.folder)).toBeInTheDocument();
    const [broken, words] = Array.from(plugins.children) as HTMLElement[];
    expect(broken).toHaveTextContent("Failed");
    expect(broken).toHaveTextContent("plugin.json is not valid");
    expect(words).toHaveTextContent("Words");
    expect(words).toHaveTextContent("Loaded");
    expect(within(words).getByRole("list", { name: "Tools of Words" })).toHaveTextContent(
      "count — Count the words in a file",
    );
    expect(within(words).getByRole("list", { name: "Model providers of Words" })).toHaveTextContent(
      "Local models — Small, Large",
    );
  });

  it("says when there are no plugins", async () => {
    fakeFetch({ "GET /api/settings/plugins": { folder: "/p", plugins: [] } });
    render(<PluginsSection />);
    expect(await screen.findByText("No plugins yet.")).toBeInTheDocument();
  });
});

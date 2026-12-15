import { render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { catalog } from "@/test/catalog";
import { fakeFetch } from "@/test/fake-fetch";
import SessionDefaultsForm from "../../components/SessionDefaultsForm";

afterEach(() => vi.unstubAllGlobals());

describe("SessionDefaultsForm", () => {
  it("shows the default model's context limit and prices with their source", async () => {
    fakeFetch({
      "GET /api/models": catalog,
      "GET /api/settings/defaults": { model: catalog.default, approval_mode: "ask" },
    });
    render(<SessionDefaultsForm />);
    const details = await screen.findByRole("region", { name: "Model details" });
    expect(details).toHaveTextContent("Context1M tokens");
    expect(details).toHaveTextContent("Input$4.00");
    expect(details).toHaveTextContent("Output$20.00");
    expect(details).toHaveTextContent("Model catalog, 2026-12-15");
  });
});

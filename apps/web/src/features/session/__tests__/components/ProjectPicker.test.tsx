import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeFetch } from "@/test/fake-fetch";
import ProjectPicker from "../../components/ProjectPicker";

const ingenious = {
  id: "p1",
  name: "ingenious",
  path: "/code/ingenious",
  last_opened_at: 2,
  missing: false,
};
const other = { id: "p2", name: "other", path: "/code/other", last_opened_at: 1, missing: false };

afterEach(() => {
  vi.unstubAllGlobals();
  window.history.replaceState(null, "", "/");
});

describe("ProjectPicker", () => {
  it("shows the open project and marks it in the list", async () => {
    fakeFetch({ "GET /api/projects/p1": ingenious, "GET /api/projects": [ingenious, other] });
    render(<ProjectPicker projectId="p1" />);
    await userEvent.click(await screen.findByRole("button", { name: "Project: ingenious" }));
    expect(await screen.findByRole("menuitemradio", { name: "ingenious" })).toHaveAttribute(
      "aria-checked",
      "true",
    );
  });

  it("choosing another project opens it", async () => {
    fakeFetch({ "GET /api/projects/p1": ingenious, "GET /api/projects": [ingenious, other] });
    render(<ProjectPicker projectId="p1" />);
    await userEvent.click(await screen.findByRole("button", { name: "Project: ingenious" }));
    await userEvent.click(await screen.findByRole("menuitemradio", { name: "other" }));
    await waitFor(() => expect(window.location.pathname).toBe("/projects/p2"));
  });

  it("says why the list could not load", async () => {
    fakeFetch({
      "GET /api/projects/p1": ingenious,
      "GET /api/projects": () => ({ status: 500, body: { error: "db locked" } }),
    });
    render(<ProjectPicker projectId="p1" />);
    await userEvent.click(await screen.findByRole("button", { name: "Project: ingenious" }));
    expect(await screen.findByText("db locked")).toBeInTheDocument();
  });
});

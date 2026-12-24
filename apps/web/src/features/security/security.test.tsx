import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Project, SecurityFinding, SecurityScan, SecuritySimulation } from "@/protocol";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";
import { severityRank, shortName } from "./api";
import { sectionOf } from "./security-page";

const finding = (fields: Partial<SecurityFinding> = {}): SecurityFinding => ({
  id: "f1",
  kind: "finding",
  scan_id: "s1",
  repo: "/work/api",
  scanner: "osv",
  severity: "high",
  title: "Prototype pollution in lodash",
  detail: "lodash before 4.17.21 lets a crafted key change Object.prototype.",
  package: "lodash",
  version: "4.17.15",
  advisory: "GHSA-p6mc",
  fix: "Upgrade to 4.17.21",
  path: null,
  line: null,
  status: "open",
  status_reason: null,
  status_at: null,
  work_item_id: null,
  created_at: Date.now() - 86_400_000,
  updated_at: Date.now() - 60_000,
  ...fields,
});

const project: Project = {
  id: "p1",
  name: "api",
  path: "/work/api",
  last_opened_at: 1,
  missing: false,
  allow_network: false,
};

const scan = (fields: Partial<SecurityScan> = {}): SecurityScan => ({
  id: "s1",
  repo: "/work/api",
  branch: null,
  kind: "dependencies",
  state: "running",
  session_id: null,
  findings: 0,
  error: null,
  created_at: Date.now(),
  started_at: Date.now(),
  finished_at: null,
  ...fields,
});

const simulation = (fields: Partial<SecuritySimulation> = {}): SecuritySimulation => ({
  id: "sim1",
  project_id: "p1",
  repo: "/work/api",
  scenarios: ["prompt-injection"],
  state: "pending",
  session_id: null,
  threats: 0,
  error: null,
  requested_at: Date.now(),
  decided_at: null,
  finished_at: null,
  ...fields,
});

const base = {
  "GET /api/repositories": () => [project],
  "GET /api/security/bot": () => ({
    plan: "pro",
    unlocked: true,
    plans: ["free", "pro"],
    bots: [],
  }),
  "GET /api/work-items": () => [],
};

const bodyRows = () => screen.getAllByRole("row").slice(1);

describe("security hub", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("names sections and orders severities", () => {
    expect(sectionOf("threats")).toBe("threats");
    expect(sectionOf("nope")).toBe("overview");
    expect(sectionOf(undefined)).toBe("overview");
    expect(severityRank("critical")).toBeLessThan(severityRank("low"));
    expect(severityRank("weird")).toBe(5);
    expect(shortName("/work/api/")).toBe("api");
  });

  it("shows the overview counts", async () => {
    renderApp("/security", {
      ...base,
      "GET /api/security/overview": () => ({
        findings: { critical: 1, high: 2, medium: 0, low: 0, info: 0 },
        threats: { critical: 0, high: 1, medium: 0, low: 0, info: 0 },
        scans: 4,
        running: 0,
        last_scan_at: null,
      }),
    });
    expect(await screen.findByText("3 open findings")).toBeInTheDocument();
    expect(screen.getByText("No scan yet")).toBeInTheDocument();
  });

  it("filters findings by severity and dismisses one with a reason", async () => {
    let current = [finding(), finding({ id: "f2", severity: "low", title: "Old banner" })];
    const { host } = renderApp("/security/findings", {
      ...base,
      "GET /api/security/findings": () => current,
      "PUT /api/security/findings/f1/status": ({ body }) => {
        const { status, reason } = body as { status: string; reason: string | null };
        current = current.map((f) => (f.id === "f1" ? { ...f, status, status_reason: reason } : f));
        return current[0];
      },
    });
    expect(await screen.findByText("Prototype pollution in lodash")).toBeInTheDocument();
    expect(bodyRows()).toHaveLength(2);
    await userEvent.click(screen.getByRole("button", { name: "Severity" }));
    await userEvent.click(await screen.findByRole("option", { name: /High/ }));
    await waitFor(() => expect(bodyRows()).toHaveLength(1));
    await userEvent.keyboard("{Escape}");
    await userEvent.click(screen.getByText("Prototype pollution in lodash"));
    const sheet = await screen.findByRole("dialog");
    await userEvent.type(
      within(sheet).getByRole("textbox", { name: "Reason" }),
      "Not shipped to users",
    );
    await userEvent.click(within(sheet).getByRole("button", { name: "Dismiss" }));
    await waitFor(() =>
      expect(host.calls.find((c) => c.path === "/api/security/findings/f1/status")?.body).toEqual({
        status: "dismissed",
        reason: "Not shipped to users",
      }),
    );
    expect(await within(sheet).findByRole("button", { name: "Reopen" })).toBeInTheDocument();
  });

  it("links a finding to a new work item", async () => {
    const { host } = renderApp("/security/findings", {
      ...base,
      "GET /api/security/findings": () => [finding()],
      "POST /api/security/findings/f1/work-item": () => finding({ work_item_id: "w1" }),
    });
    await userEvent.click(await screen.findByText("Prototype pollution in lodash"));
    const sheet = await screen.findByRole("dialog");
    await userEvent.click(within(sheet).getByRole("button", { name: "Create work item" }));
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.path === "/api/security/findings/f1/work-item")?.body,
      ).toEqual({ work_item_id: null }),
    );
  });

  it("starts a scan and follows it until it finishes", async () => {
    let scans: SecurityScan[] = [];
    const { host } = renderApp("/security/scans", {
      ...base,
      "GET /api/security/scans": () => scans,
      "POST /api/security/scans": ({ body }) => {
        scans = [scan({ kind: (body as { kind: string }).kind })];
        return scans[0];
      },
    });
    const form = await screen.findByRole("form", { name: "Start scan" });
    await userEvent.type(within(form).getByRole("textbox", { name: "Branch" }), "main");
    await userEvent.click(within(form).getByRole("button", { name: "Start scan" }));
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.method === "POST" && c.path === "/api/security/scans")?.body,
      ).toEqual({
        project_id: "p1",
        branch: "main",
        kind: "dependencies",
      }),
    );
    expect(await screen.findByText("Running")).toBeInTheDocument();
    scans = [scan({ state: "done", findings: 3 })];
    expect(await screen.findByText("3 findings", undefined, { timeout: 5000 })).toBeInTheDocument();
  });

  it("requests a red-team simulation and approves it", async () => {
    let sims: SecuritySimulation[] = [];
    const { host } = renderApp("/security/red-teaming", {
      ...base,
      "GET /api/security/scenarios": () => [
        { id: "prompt-injection", title: "Prompt injection", brief: "Tries to steer the agent." },
      ],
      "GET /api/security/simulations": () => sims,
      "POST /api/security/simulations": ({ body }) => {
        sims = [simulation({ scenarios: (body as { scenarios: string[] }).scenarios })];
        return sims[0];
      },
      "POST /api/security/simulations/sim1/approve": () => {
        sims = [simulation({ state: "running" })];
        return sims[0];
      },
    });
    const form = await screen.findByRole("form", { name: "Request simulation" });
    await userEvent.click(await within(form).findByRole("checkbox", { name: /Prompt injection/ }));
    await userEvent.click(within(form).getByRole("button", { name: "Request simulation" }));
    expect(await screen.findByText("Waiting for approval")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Approve" }));
    await waitFor(() =>
      expect(host.calls.some((c) => c.path === "/api/security/simulations/sim1/approve")).toBe(
        true,
      ),
    );
    expect(await screen.findByText("Running")).toBeInTheDocument();
  });

  it("locks the Security Bot on a free plan", async () => {
    renderApp("/security/security-bot", {
      ...base,
      "GET /api/security/bot": () => ({
        plan: "free",
        unlocked: false,
        plans: ["free", "pro"],
        bots: [],
      }),
    });
    expect(await screen.findByText("The Security Bot needs a paid plan")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Open Security Bot" })).toBeDisabled();
  });
});

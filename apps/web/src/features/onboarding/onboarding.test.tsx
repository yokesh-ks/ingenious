import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { HostProvider, storedToken } from "@/host";
import { fakeHost } from "@/test/fake-host";
import { OnboardingGuide } from "./guide";
import { PairPage } from "./pair";

const providers = [
  {
    provider: "anthropic",
    name: "Anthropic",
    description: "",
    hint: null,
    source: null,
    env_var: "ANTHROPIC_API_KEY",
    custom: false,
  },
];

describe("first run", () => {
  it("says what the first task still needs and connects a provider", async () => {
    const host = fakeHost({
      "GET /api/prerequisites": () => [{ kind: "git", ok: true, detail: "git 2.47" }],
      "GET /api/settings/providers": () => providers,
      "GET /api/repositories": () => [],
      "GET /api/settings/ollama": () => ({ base_url: "", reachable: false, models: [] }),
      "PUT /api/settings/providers/anthropic/key": () => ({
        ...providers[0],
        source: "stored",
        hint: "abcd",
      }),
      "POST /api/settings/providers/anthropic/key/test": () => ({ ok: true, message: null }),
    });
    render(
      <HostProvider client={host.client()}>
        <OnboardingGuide />
      </HostProvider>,
    );
    expect(
      await screen.findByText(
        "Before the first task, Ingenious still needs a model provider, a repository.",
      ),
    ).toBeInTheDocument();
    await userEvent.type(await screen.findByLabelText("Connect Anthropic"), "sk-ant-1");
    await userEvent.click(screen.getByRole("button", { name: "Connect" }));
    expect(
      await screen.findByText("Anthropic answered the test call. You're set up."),
    ).toBeInTheDocument();
    expect(host.calls.find((c) => c.method === "PUT")?.body).toEqual({ key: "sk-ant-1" });
  });
});

const device = (capabilities: string[]) => ({
  devices: [
    {
      id: "d1",
      name: "Browser",
      platform: "web",
      created_at: 1,
      last_seen: null,
      revoked_at: null,
      capabilities,
      policy: "ask_for_changes",
    },
  ],
});

describe("pairing", () => {
  beforeEach(() => localStorage.clear());

  it("claims the code, keeps the token and shows what the browser may do", async () => {
    const host = fakeHost({
      "POST /api/pairing/claim": () => ({ device_id: "d1", token: "tok-1" }),
      "GET /api/devices": () => device(["chat", "usage"]),
    });
    render(
      <HostProvider client={host.client()}>
        <PairPage code="ABC123" />
      </HostProvider>,
    );
    const list = await screen.findByRole("list", { name: "What this browser may do" });
    expect(list).toHaveTextContent("Chat");
    expect(list).toHaveTextContent("Usage");
    expect(screen.getByText("Changes wait for approval on the host.")).toBeInTheDocument();
    expect(storedToken("http://host.test")).toBe("tok-1");
    expect(host.calls[0]?.body).toMatchObject({ code: "ABC123", platform: "web" });
    expect(host.calls.find((c) => c.path === "/api/devices")?.auth).toBe("Bearer tok-1");
  });

  it("says when the host has not granted anything yet", async () => {
    const host = fakeHost({
      "POST /api/pairing/claim": () => ({ device_id: "d1", token: "tok-1" }),
      "GET /api/devices": () => device([]),
    });
    render(
      <HostProvider client={host.client()}>
        <PairPage code="ABC123" />
      </HostProvider>,
    );
    expect(await screen.findByText(/^Nothing yet\./)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Open Ingenious" })).toBeInTheDocument();
  });

  it("says when the link has no code", () => {
    render(
      <HostProvider client={fakeHost().client()}>
        <PairPage />
      </HostProvider>,
    );
    expect(screen.getByRole("alert")).toHaveTextContent("This link has no pairing code.");
  });
});

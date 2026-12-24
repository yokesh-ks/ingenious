import { render, screen } from "@testing-library/react";
import { fakeHost, jsonError } from "@/test/fake-host";
import { HostProvider } from "./context";
import { HostGate } from "./host-gate";

function renderGate(host: ReturnType<typeof fakeHost>) {
  render(
    <HostProvider client={host.client()}>
      <HostGate>
        <p>App ready</p>
      </HostGate>
    </HostProvider>,
  );
}

describe("HostGate", () => {
  it("shows the app once the handshake succeeds", async () => {
    renderGate(fakeHost());
    expect(screen.getByRole("heading", { name: "Connecting to the host" })).toBeInTheDocument();
    expect(await screen.findByText("App ready")).toBeInTheDocument();
  });

  it("explains a version mismatch", async () => {
    renderGate(
      fakeHost({
        "POST /api/protocol/handshake": () => ({
          host: { version: 9, min_version: 8, capabilities: [] },
          granted: [],
          device_id: null,
        }),
      }),
    );
    expect(
      await screen.findByRole("heading", { name: "This app and the host need updating to match" }),
    ).toBeInTheDocument();
  });

  it("asks an unpaired device to pair", async () => {
    renderGate(fakeHost({ "POST /api/protocol/handshake": () => jsonError(401, "unpaired") }));
    expect(
      await screen.findByRole("heading", { name: "This device is not paired with the host" }),
    ).toBeInTheDocument();
  });
});

import { useQuery } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { HostProvider, normaliseHost, storedHost, storedToken, storeToken, useHost } from ".";
import { HostPicker } from "./host-picker";

function Base() {
  const host = useHost();
  const seen = useQuery({ queryKey: ["probe"], queryFn: () => host.base || "local" });
  return <p data-testid="base">{seen.data}</p>;
}

describe("host switching", () => {
  beforeEach(() => localStorage.clear());

  it("normalises typed addresses", () => {
    expect(normaliseHost("192.168.1.20:3000")).toBe("http://192.168.1.20:3000");
    expect(normaliseHost(" https://host.example/path/ ")).toBe("https://host.example");
    expect(normaliseHost("")).toBe("");
    expect(normaliseHost("ftp://x")).toBeNull();
    expect(normaliseHost("http://")).toBeNull();
  });

  it("keeps a pairing per host", () => {
    storeToken("local-token");
    storeToken("remote-token", "http://10.0.0.2:3000");
    expect(storedToken()).toBe("local-token");
    expect(storedToken("http://10.0.0.2:3000")).toBe("remote-token");
  });

  it("moves to another host with an empty cache, and back", async () => {
    render(
      <HostProvider>
        <Base />
        <HostPicker />
      </HostProvider>,
    );
    expect(await screen.findByText("local")).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText("Host address"), "10.0.0.2:3000");
    await userEvent.click(screen.getByRole("button", { name: "Use this host" }));
    expect(await screen.findByText("http://10.0.0.2:3000")).toBeInTheDocument();
    expect(storedHost()).toBe("http://10.0.0.2:3000");
    expect(screen.getByText("Talking to the host at http://10.0.0.2:3000.")).toBeInTheDocument();
    await userEvent.click(
      screen.getByRole("button", { name: "Use the host that served this page" }),
    );
    expect(await screen.findByText("local")).toBeInTheDocument();
    expect(storedHost()).toBe("");
  });

  it("says when the address cannot be used", async () => {
    render(
      <HostProvider>
        <HostPicker />
      </HostProvider>,
    );
    await userEvent.type(screen.getByLabelText("Host address"), "ftp://nope");
    await userEvent.click(screen.getByRole("button", { name: "Use this host" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Type a host address");
  });
});

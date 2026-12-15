import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import PreviewTab, { parsePort, previewUrl } from "../../components/PreviewTab";

describe("PreviewTab", () => {
  it("asks for a port before it shows anything", async () => {
    const onPort = vi.fn();
    render(<PreviewTab sessionId="s1" onPort={onPort} />);
    expect(
      screen.getByText("Enter the port of a web app this session's commands started."),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Reload" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Open in new tab" })).toBeDisabled();
    await userEvent.type(screen.getByRole("textbox", { name: "Port" }), "8765{Enter}");
    expect(onPort).toHaveBeenCalledWith(8765);
  });

  it("refuses something that is not a port", async () => {
    const onPort = vi.fn();
    render(<PreviewTab sessionId="s1" onPort={onPort} />);
    await userEvent.type(screen.getByRole("textbox", { name: "Port" }), "70000{Enter}");
    expect(onPort).not.toHaveBeenCalled();
    expect(screen.getByText("Enter a port from 1 to 65535")).toBeInTheDocument();
  });

  it("shows the port through the server, reloads it and opens it in a new tab", async () => {
    render(<PreviewTab sessionId="s 1" port={8765} onPort={() => {}} />);
    const frame = screen.getByTitle("Preview of port 8765");
    expect(frame).toHaveAttribute("src", "/preview/s%201/8765/");
    const link = screen.getByRole("link", { name: "Open in new tab" });
    expect(link).toHaveAttribute("href", "/preview/s%201/8765/");
    expect(link).toHaveAttribute("target", "_blank");
    expect(link).toHaveAttribute("rel", "noopener noreferrer");
    await userEvent.click(screen.getByRole("button", { name: "Reload" }));
    // A new frame loads the page again.
    expect(screen.getByTitle("Preview of port 8765")).not.toBe(frame);
  });

  it("shows the page the agent opened inside the app", () => {
    render(<PreviewTab sessionId="s1" port={5173} page="/about?x=1" onPort={() => {}} />);
    expect(screen.getByTitle("Preview of port 5173")).toHaveAttribute(
      "src",
      "/preview/s1/5173/about?x=1",
    );
    expect(screen.getByRole("link", { name: "Open in new tab" })).toHaveAttribute(
      "href",
      "/preview/s1/5173/about?x=1",
    );
  });

  it("reads ports the way people type them", () => {
    expect(parsePort("3000")).toBe(3000);
    expect(parsePort(" :8080 ")).toBe(8080);
    expect(parsePort("0")).toBeNull();
    expect(parsePort("80a")).toBeNull();
    expect(previewUrl("s1", 5173)).toBe("/preview/s1/5173/");
    expect(previewUrl("s1", 5173, "/")).toBe("/preview/s1/5173/");
    expect(previewUrl("s1", 5173, "/a/b")).toBe("/preview/s1/5173/a/b");
  });
});

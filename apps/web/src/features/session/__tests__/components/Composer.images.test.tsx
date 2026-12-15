import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import Composer from "../../components/Composer";

function setup(props: Partial<Parameters<typeof Composer>[0]> = {}) {
  const onSend = vi.fn(() => true);
  render(<Composer onSend={onSend} {...props} />);
  return {
    onSend,
    input: screen.getByPlaceholderText(/ask ingenious/i),
    button: screen.getByRole("button", { name: /send message/i }),
  };
}

function png(name = "shot.png") {
  return new File([new Uint8Array([0x89, 0x50, 0x4e, 0x47])], name, { type: "image/png" });
}

const shot = { name: "shot.png", media_type: "image/png", data: "iVBORw==" };

describe("Composer images", () => {
  it("attaches an image from the attach button and sends it with the message", async () => {
    const { input, onSend } = setup();
    expect(screen.getByRole("button", { name: "Attach images" })).toBeInTheDocument();
    await userEvent.upload(screen.getByLabelText("Image files"), png());

    const chip = await screen.findByRole("img", { name: "shot.png" });
    expect(chip).toHaveAttribute("src", "data:image/png;base64,iVBORw==");
    await userEvent.type(input, "What is on it?{Enter}");

    expect(onSend).toHaveBeenCalledWith("What is on it?", { images: [shot] });
    expect(screen.queryByRole("img", { name: "shot.png" })).not.toBeInTheDocument();
  });

  it("attaches an image dropped on the composer", async () => {
    setup();
    fireEvent.drop(screen.getByRole("form", { name: "Composer" }), {
      dataTransfer: { files: [png("drop.png")], types: ["Files"] },
    });
    expect(await screen.findByRole("img", { name: "drop.png" })).toBeInTheDocument();
  });

  it("attaches an image pasted from the clipboard", async () => {
    const { input } = setup();
    fireEvent.paste(input, { clipboardData: { files: [png("image.png")] } });
    expect(await screen.findByRole("img", { name: "image.png" })).toBeInTheDocument();
  });

  it("sends images with no text, and a removed image is not sent", async () => {
    const { button, onSend } = setup();
    expect(button).toBeDisabled();
    await userEvent.upload(screen.getByLabelText("Image files"), [png(), png("other.png")]);
    await screen.findByRole("img", { name: "other.png" });
    expect(button).toBeEnabled();

    await userEvent.click(screen.getByRole("button", { name: "Remove other.png" }));
    expect(screen.queryByRole("img", { name: "other.png" })).not.toBeInTheDocument();
    await userEvent.click(button);

    expect(onSend).toHaveBeenCalledWith("", { images: [shot] });
  });

  it("says why an image cannot be sent instead of attaching it", async () => {
    const { button } = setup();
    const huge = new File([new Uint8Array(6 * 1024 * 1024)], "huge.png", { type: "image/png" });
    fireEvent.drop(screen.getByRole("form", { name: "Composer" }), {
      dataTransfer: {
        files: [huge, new File(["x"], "notes.txt", { type: "text/plain" })],
        types: ["Files"],
      },
    });
    expect(await screen.findByRole("status")).toHaveTextContent(
      "huge.png is too large to send (6.0 MB); images can be at most 5.0 MB.",
    );
    expect(screen.queryByRole("list", { name: "Attached images" })).not.toBeInTheDocument();
    expect(button).toBeDisabled();
  });

  it("refuses images when the model cannot read them", async () => {
    const reason = "Model M cannot read images; choose a model that can.";
    setup({ imagesUnsupported: reason });
    await userEvent.upload(screen.getByLabelText("Image files"), png());
    expect(await screen.findByRole("status")).toHaveTextContent(reason);
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
  });

  it("does not send attached images after a switch to a model that cannot read them", async () => {
    const onSend = vi.fn(() => true);
    const { rerender } = render(<Composer onSend={onSend} />);
    await userEvent.upload(screen.getByLabelText("Image files"), png());
    await screen.findByRole("img", { name: "shot.png" });
    const reason = "Model M cannot read images; choose a model that can.";
    rerender(<Composer onSend={onSend} imagesUnsupported={reason} />);
    await userEvent.click(screen.getByRole("button", { name: /send message/i }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(reason));
    expect(onSend).not.toHaveBeenCalled();
  });
});

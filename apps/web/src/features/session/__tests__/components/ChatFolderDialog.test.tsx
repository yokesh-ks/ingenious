import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ChatFolder } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import ChatFolderDialog from "../../components/ChatFolderDialog";

afterEach(() => vi.unstubAllGlobals());

const folder: ChatFolder = {
  id: "f1",
  name: "Client",
  instruction: "Be brief.",
  created_at: 1,
  files: ["brief.pdf"],
};

describe("ChatFolderDialog", () => {
  it("adds and removes a folder's reference files at once", async () => {
    const fetch = fakeFetch({
      "PUT /api/chat-folders/f1/files/notes.md": { ...folder, files: ["brief.pdf", "notes.md"] },
      "DELETE /api/chat-folders/f1/files/brief.pdf": { ...folder, files: ["notes.md"] },
    });
    render(<ChatFolderDialog open folder={folder} onClose={() => {}} />);
    const list = screen.getByRole("list", { name: "Reference files" });
    expect(within(list).getByText("brief.pdf")).toBeInTheDocument();
    expect(screen.getByRole("dialog")).toHaveTextContent(/read-only copies/i);

    const notes = new File(["# Notes"], "notes.md", { type: "text/markdown" });
    await userEvent.upload(screen.getByLabelText("Reference files to add"), notes);
    expect(await within(list).findByText("notes.md")).toBeInTheDocument();
    expect(fetch).toHaveBeenCalledWith(
      "/api/chat-folders/f1/files/notes.md",
      expect.objectContaining({ method: "PUT", body: notes }),
    );

    await userEvent.click(screen.getByRole("button", { name: "Remove brief.pdf" }));
    await waitFor(() => expect(within(list).queryByText("brief.pdf")).toBeNull());
    expect(fetch).toHaveBeenCalledWith(
      "/api/chat-folders/f1/files/brief.pdf",
      expect.objectContaining({ method: "DELETE" }),
    );
  });

  it("adds the files picked for a new folder once it is created", async () => {
    const created = { ...folder, files: [] };
    const fetch = fakeFetch({
      "POST /api/chat-folders": created,
      "PUT /api/chat-folders/f1/files/a.txt": { ...created, files: ["a.txt"] },
    });
    const onClose = vi.fn();
    render(<ChatFolderDialog open folder={null} onClose={onClose} />);
    await userEvent.type(screen.getByLabelText("Name"), "Client");
    await userEvent.upload(
      screen.getByLabelText("Reference files to add"),
      new File(["a"], "a.txt", { type: "text/plain" }),
    );
    expect(screen.getByRole("list", { name: "Reference files" })).toHaveTextContent("a.txt");
    expect(fetch).not.toHaveBeenCalled();

    await userEvent.click(screen.getByRole("button", { name: "Create folder" }));

    await waitFor(() => expect(onClose).toHaveBeenCalled());
    const calls = fetch.mock.calls.map(([url, init]) => `${init?.method} ${url}`);
    expect(calls).toEqual(["POST /api/chat-folders", "PUT /api/chat-folders/f1/files/a.txt"]);
  });
});

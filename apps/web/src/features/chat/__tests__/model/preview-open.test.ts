import { describe, expect, it } from "vitest";
import { previewDetail, previewTarget } from "../../model/preview-open";

describe("preview_open", () => {
  it("reads the port and page from a call's arguments or result", () => {
    expect(previewTarget({ port: 5173 })).toEqual({ port: 5173, page: "/" });
    expect(previewTarget({ port: 5173, path: "about" })).toEqual({ port: 5173, page: "/about" });
    expect(previewTarget({ port: 8000, path: "/a?b=1" })).toEqual({ port: 8000, page: "/a?b=1" });
    expect(previewTarget({ port: "5173" })).toBeNull();
    expect(previewTarget({ port: 0 })).toBeNull();
    expect(previewTarget(null)).toBeNull();
  });

  it("shows the address in the row", () => {
    expect(previewDetail({ port: 5173 })).toBe("localhost:5173");
    expect(previewDetail({ port: 5173, path: "/about" })).toBe("localhost:5173/about");
    expect(previewDetail({})).toBe("");
  });
});

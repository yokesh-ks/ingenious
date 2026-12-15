import { describe, expect, it } from "vitest";
import { findMentionToken, insertMention, matchFiles, splitPath } from "../file-mentions";

describe("findMentionToken", () => {
  it("finds an @ at the start or after whitespace", () => {
    expect(findMentionToken("@ap", 3)).toEqual({ start: 0, query: "ap" });
    expect(findMentionToken("look at @src/a", 14)).toEqual({ start: 8, query: "src/a" });
  });
  it("ignores an @ inside a word or behind whitespace", () => {
    expect(findMentionToken("me@example", 10)).toBeNull();
    expect(findMentionToken("@a b", 4)).toBeNull();
  });
});

describe("matchFiles", () => {
  const files = ["apps/web/src/App.tsx", "docs/app-notes.md", "server/main.rs", "a/App.tsx"];
  it("filters by path, ignoring case", () => {
    expect(matchFiles(files, "main")).toEqual(["server/main.rs"]);
  });
  it("keeps same-named files apart by path", () => {
    expect(matchFiles(files, "app.tsx")).toEqual(["apps/web/src/App.tsx", "a/App.tsx"]);
  });
  it("lists file-name matches before folder matches and caps the list", () => {
    expect(matchFiles(["app/x.ts", "y/app.ts"], "app")).toEqual(["y/app.ts", "app/x.ts"]);
    const many = Array.from({ length: 30 }, (_, i) => `f${i}.ts`);
    expect(matchFiles(many, "")).toHaveLength(8);
    expect(matchFiles(many, "", 20)).toHaveLength(20);
  });
});

describe("splitPath", () => {
  it("separates the name from its folder", () => {
    expect(splitPath("apps/web/App.tsx")).toEqual({ name: "App.tsx", folder: "apps/web" });
    expect(splitPath("README.md")).toEqual({ name: "README.md", folder: "" });
  });
});

describe("insertMention", () => {
  it("replaces the token with the path and moves the caret past it", () => {
    const token = { start: 4, query: "ap" };
    expect(insertMention("see @ap now", 7, token, "apps/a.ts")).toEqual({
      text: "see @apps/a.ts  now",
      caret: 15,
    });
  });
});

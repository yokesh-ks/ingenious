/** A file name being typed after `@` in the composer. */
export interface MentionToken {
  /** Index of the `@` in the text. */
  start: number;
  /** What was typed after the `@`. */
  query: string;
}

/** Most files the autocomplete lists at once. */
export const MAX_MENTION_MATCHES = 8;

/**
 * The `@` mention the caret is inside: the `@` must start the text or follow
 * whitespace, and no whitespace may sit between it and the caret.
 */
export function findMentionToken(text: string, caret: number): MentionToken | null {
  const match = /(?:^|\s)@(\S*)$/.exec(text.slice(0, caret));
  if (!match) return null;
  return { start: caret - match[1].length - 1, query: match[1] };
}

/**
 * The files whose path contains `query` (ignoring case), file-name matches
 * first, at most `MAX_MENTION_MATCHES`. `files` keeps its order within each group.
 */
export function matchFiles(files: string[], query: string): string[] {
  const needle = query.toLowerCase();
  const byName: string[] = [];
  const byPath: string[] = [];
  for (const file of files) {
    const path = file.toLowerCase();
    if (!path.includes(needle)) continue;
    const name = path.slice(path.lastIndexOf("/") + 1);
    (name.includes(needle) ? byName : byPath).push(file);
    if (byName.length >= MAX_MENTION_MATCHES) break;
  }
  return [...byName, ...byPath].slice(0, MAX_MENTION_MATCHES);
}

/** Splits a path into its file name and the folder it sits in ("" at the root). */
export function splitPath(path: string): { name: string; folder: string } {
  const slash = path.lastIndexOf("/");
  return slash < 0
    ? { name: path, folder: "" }
    : { name: path.slice(slash + 1), folder: path.slice(0, slash) };
}

/** Replaces the mention token with `@path ` and returns the new text and caret. */
export function insertMention(
  text: string,
  caret: number,
  token: MentionToken,
  path: string,
): { text: string; caret: number } {
  const inserted = `@${path} `;
  return {
    text: text.slice(0, token.start) + inserted + text.slice(caret),
    caret: token.start + inserted.length,
  };
}

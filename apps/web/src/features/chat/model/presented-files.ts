import type { JsonValue, PresentedFile } from "@/api/types";
import type { ChatTurn } from "./build-chat";

/** The tool through which the agent presents its result files (PRD §6.2 Chats). */
export const PRESENT_FILES = "present_files";

function filesOf(meta: JsonValue | null): PresentedFile[] {
  if (!meta || typeof meta !== "object" || Array.isArray(meta)) return [];
  const files = meta.files;
  if (!Array.isArray(files)) return [];
  return files.flatMap((file) => {
    if (!file || typeof file !== "object" || Array.isArray(file)) return [];
    const { path, name } = file;
    return typeof path === "string" && typeof name === "string" ? [{ path, name }] : [];
  });
}

/** The files a turn's successful `present_files` calls presented, each once, in order. */
export function presentedFiles(turn: ChatTurn): PresentedFile[] {
  const out: PresentedFile[] = [];
  for (const node of turn.nodes) {
    if (node.kind !== "group") continue;
    for (const item of node.items) {
      if (item.role !== "tool" || item.name !== PRESENT_FILES || item.status !== "done") continue;
      for (const file of filesOf(item.meta)) {
        if (!out.some((f) => f.path === file.path)) out.push(file);
      }
    }
  }
  return out;
}

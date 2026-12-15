import type { JsonValue } from "@/api/types";

/** The tool through which the agent opens the Preview tab (PRD §6.2
 * Workspace panel). */
export const PREVIEW_OPEN = "preview_open";

/** Where a `preview_open` call points: a port and a page inside the app. */
export interface PreviewTarget {
  port: number;
  /** Starts with `/`. */
  page: string;
}

/** The port and page in a `preview_open` call's arguments or result. */
export function previewTarget(value: JsonValue | null): PreviewTarget | null {
  if (!value || typeof value !== "object" || Array.isArray(value)) return null;
  const { port, path } = value;
  if (typeof port !== "number" || !Number.isInteger(port) || port < 1 || port > 65535) return null;
  const page = typeof path === "string" && path.trim() !== "" ? path.trim() : "/";
  return { port, page: page.startsWith("/") ? page : `/${page}` };
}

/** A `preview_open` row's detail: the address it shows, `localhost:5173/about`. */
export function previewDetail(args: JsonValue): string {
  const target = previewTarget(args);
  if (!target) return "";
  return `localhost:${target.port}${target.page === "/" ? "" : target.page}`;
}

import { useState } from "react";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { t } from "@/i18n";

/** A diff line; `id` is its place in the diff, which never changes. */
type Line = {
  id: number;
  kind: "same" | "added" | "removed" | "hunk";
  text: string;
  old: number | null;
  new: number | null;
};

/** The lines of a unified diff with their old and new line numbers. File headers are left out. */
export function parseDiff(diff: string): Line[] {
  const lines: Line[] = [];
  let oldNo = 0;
  let newNo = 0;
  for (const raw of diff.split("\n")) {
    if (
      raw.startsWith("--- ") ||
      raw.startsWith("+++ ") ||
      raw.startsWith("diff ") ||
      raw.startsWith("index ")
    )
      continue;
    const hunk = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/.exec(raw);
    if (hunk) {
      oldNo = Number(hunk[1]);
      newNo = Number(hunk[2]);
      lines.push({ id: lines.length, kind: "hunk", text: raw, old: null, new: null });
    } else if (raw.startsWith("+")) {
      lines.push({ id: lines.length, kind: "added", text: raw.slice(1), old: null, new: newNo++ });
    } else if (raw.startsWith("-")) {
      lines.push({
        id: lines.length,
        kind: "removed",
        text: raw.slice(1),
        old: oldNo++,
        new: null,
      });
    } else if (raw !== "" || lines.length > 0) {
      lines.push({
        id: lines.length,
        kind: "same",
        text: raw.startsWith(" ") ? raw.slice(1) : raw,
        old: oldNo++,
        new: newNo++,
      });
    }
  }
  while (lines.at(-1)?.kind === "same" && lines.at(-1)?.text === "") lines.pop();
  return lines;
}

type Row = { id: number; left: Line | null; right: Line | null; hunk?: string };

/** Pairs removed and added lines so a side-by-side view lines them up. */
export function splitRows(lines: Line[]): Row[] {
  const rows: Row[] = [];
  let removed: Line[] = [];
  let added: Line[] = [];
  const flush = () => {
    for (let i = 0; i < Math.max(removed.length, added.length); i++) {
      rows.push({ id: rows.length, left: removed[i] ?? null, right: added[i] ?? null });
    }
    removed = [];
    added = [];
  };
  for (const line of lines) {
    if (line.kind === "removed") removed.push(line);
    else if (line.kind === "added") added.push(line);
    else {
      flush();
      rows.push(
        line.kind === "hunk"
          ? { id: rows.length, left: null, right: null, hunk: line.text }
          : { id: rows.length, left: line, right: line },
      );
    }
  }
  flush();
  return rows;
}

const tone = (kind: Line["kind"] | undefined) =>
  kind === "added"
    ? "bg-done-wash text-added"
    : kind === "removed"
      ? "bg-fault-wash text-removed"
      : "";
const mark = (kind: Line["kind"]) => (kind === "added" ? "+" : kind === "removed" ? "-" : " ");

/** A diff, inline or side by side; the reader switches between the two. */
export function DiffView({
  diff,
  defaultMode = "inline",
}: {
  diff: string;
  defaultMode?: "inline" | "split";
}) {
  const [mode, setMode] = useState<"inline" | "split">(defaultMode);
  const lines = parseDiff(diff);
  return (
    <div className="overflow-hidden rounded-lg border border-line bg-surface-sunken">
      <div className="flex h-8 items-center justify-end border-b border-line px-1">
        <ToggleGroup
          type="single"
          size="sm"
          value={mode}
          onValueChange={(value) => value && setMode(value as "inline" | "split")}
          aria-label={t("web.diff.layout")}
        >
          <ToggleGroupItem value="inline" className="h-6 px-2 text-xs">
            {t("web.diff.inline")}
          </ToggleGroupItem>
          <ToggleGroupItem value="split" className="h-6 px-2 text-xs">
            {t("web.diff.split")}
          </ToggleGroupItem>
        </ToggleGroup>
      </div>
      <div className="max-h-96 overflow-auto font-mono text-xs leading-5">
        {mode === "inline" ? (
          <table className="w-full border-collapse" aria-label={t("web.diff.inline")}>
            <tbody>
              {lines.map((line) =>
                line.kind === "hunk" ? (
                  <tr key={line.id} className="text-ink-faint">
                    <td colSpan={3} className="px-2">
                      {line.text}
                    </td>
                  </tr>
                ) : (
                  <tr key={line.id} className={tone(line.kind)}>
                    <td className="w-10 px-2 text-right text-ink-faint select-none">
                      {line.old ?? ""}
                    </td>
                    <td className="w-10 px-2 text-right text-ink-faint select-none">
                      {line.new ?? ""}
                    </td>
                    <td className="px-2 whitespace-pre">
                      <span className="select-none">{mark(line.kind)}</span>
                      {line.text}
                    </td>
                  </tr>
                ),
              )}
            </tbody>
          </table>
        ) : (
          <table className="w-full table-fixed border-collapse" aria-label={t("web.diff.split")}>
            <tbody>
              {splitRows(lines).map((row) =>
                row.hunk ? (
                  <tr key={row.id} className="text-ink-faint">
                    <td colSpan={4} className="px-2">
                      {row.hunk}
                    </td>
                  </tr>
                ) : (
                  <tr key={row.id}>
                    <td className="w-10 px-2 text-right text-ink-faint select-none">
                      {row.left?.old ?? ""}
                    </td>
                    <td className={`overflow-hidden px-2 whitespace-pre ${tone(row.left?.kind)}`}>
                      {row.left?.text ?? ""}
                    </td>
                    <td className="w-10 border-l border-line px-2 text-right text-ink-faint select-none">
                      {row.right?.new ?? ""}
                    </td>
                    <td className={`overflow-hidden px-2 whitespace-pre ${tone(row.right?.kind)}`}>
                      {row.right?.text ?? ""}
                    </td>
                  </tr>
                ),
              )}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}

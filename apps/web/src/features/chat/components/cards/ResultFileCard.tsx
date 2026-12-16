import type { PresentedFile } from "@/api/types";
import FileTypeIcon from "@/features/workspace-panel/components/FileTypeIcon";
import { t } from "@/i18n";
import { useOpenFile } from "@/lib/open-file";
import { cn } from "@/lib/utils";

/** What kind of file `name` is, from its extension, such as "CSV file". */
function kindOf(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot > 0 && dot < name.length - 1
    ? t("chat.resultFileCard.kindFile", { extension: name.slice(dot + 1).toUpperCase() })
    : t("chat.resultFileCard.file");
}

/**
 * A result file the agent presented, as a card under its reply; choosing it
 * opens the file's tab in the workspace panel (PRD §6.2 Chats).
 */
export function ResultFileCard({ file }: { file: PresentedFile }) {
  const openFile = useOpenFile();
  return (
    <button
      type="button"
      title={file.path}
      aria-label={t("chat.resultFileCard.open", { name: file.name })}
      disabled={!openFile}
      onClick={() => openFile?.({ path: file.path })}
      className={cn(
        "flex w-56 max-w-full items-center gap-3 rounded-xl border bg-background px-3 py-2 text-left",
        "enabled:hover:bg-muted disabled:cursor-default",
      )}
    >
      <span className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-muted">
        <FileTypeIcon path={file.name} className="size-5" />
      </span>
      <span className="flex min-w-0 flex-col">
        <span className="truncate text-sm font-medium">{file.name}</span>
        <span className="truncate text-xs text-muted-foreground">{kindOf(file.name)}</span>
      </span>
    </button>
  );
}

/** The cards of every file a turn presented. */
export default function ResultFileCards({ files }: { files: PresentedFile[] }) {
  if (files.length === 0) return null;
  return (
    <ul aria-label={t("chat.resultFileCard.resultFiles")} className="flex flex-wrap gap-2">
      {files.map((file) => (
        <li key={file.path}>
          <ResultFileCard file={file} />
        </li>
      ))}
    </ul>
  );
}

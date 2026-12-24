import { ArrowLeft, RotateCw, Save } from "lucide-react";
import { type KeyboardEvent, useState } from "react";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n";
import { useFile, useSaveFile } from "./api";
import { FilePreview, previewOf } from "./preview";

/** One open file: text in an editor that saves with Ctrl+S or ⌘S, anything else as a preview. */
export function FileView({
  base,
  path,
  line,
  onBack,
}: {
  base: string;
  path: string;
  line?: number;
  onBack: () => void;
}) {
  const preview = previewOf(path);
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex h-9 items-center gap-1 border-b border-line px-1">
        <Button variant="ghost" size="sm" className="h-7 gap-1" onClick={onBack}>
          <ArrowLeft aria-hidden className="size-3.5" />
          {t("workspace.editor.allFiles")}
        </Button>
        <span className="min-w-0 truncate font-mono text-xs text-ink-muted" title={path}>
          {path}
        </span>
      </div>
      {preview ? (
        <FilePreview base={base} path={path} preview={preview} />
      ) : (
        <Editor key={path} base={base} path={path} line={line} />
      )}
    </div>
  );
}

function Editor({ base, path, line }: { base: string; path: string; line?: number }) {
  const file = useFile(base, path);
  const save = useSaveFile(base);
  const [draft, setDraft] = useState<string | null>(null);
  if (file.isPending) return <p className="p-3 text-sm text-ink-muted">{t("inspect.loading")}</p>;
  if (file.isError) {
    return (
      <p role="alert" className="p-3 text-sm text-fault">
        {t("workspacePanel.readFailed", { error: file.error.message })}
      </p>
    );
  }
  const text = draft ?? file.data.content;
  const dirty = draft !== null && draft !== file.data.content;
  const store = () => {
    if (dirty) save.mutate({ path, content: text }, { onSuccess: () => setDraft(null) });
  };
  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
      event.preventDefault();
      store();
    }
  };
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex items-center gap-2 border-b border-line px-2 py-1 text-xs">
        <span role="status" className={dirty ? "text-decide" : "text-ink-muted"}>
          {save.error
            ? t("workspace.editor.saveFailed", { error: save.error.message })
            : dirty
              ? t("workspace.editor.unsaved")
              : save.isSuccess
                ? t("workspace.editor.saved")
                : ""}
        </span>
        <Button
          variant="ghost"
          size="sm"
          className="ml-auto h-7 gap-1"
          onClick={() => {
            setDraft(null);
            void file.refetch();
          }}
        >
          <RotateCw aria-hidden className="size-3.5" />
          {t("workspacePanel.fileTab.reload")}
        </Button>
        <Button size="sm" className="h-7 gap-1" disabled={!dirty || save.isPending} onClick={store}>
          <Save aria-hidden className="size-3.5" />
          {t("web.workspace.save")}
        </Button>
      </div>
      <textarea
        value={text}
        onChange={(e) => setDraft(e.target.value)}
        onKeyDown={onKeyDown}
        spellCheck={false}
        aria-label={t("workspace.editor.contents", { path })}
        ref={(element) => {
          if (element && line && draft === null) {
            const offset = file.data.content
              .split("\n")
              .slice(0, line - 1)
              .join("\n").length;
            element.setSelectionRange(offset, offset);
          }
        }}
        className="min-h-0 flex-1 resize-none bg-surface p-3 font-mono text-[13px] leading-relaxed outline-none"
      />
    </div>
  );
}

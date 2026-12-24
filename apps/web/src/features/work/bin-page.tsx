import { RotateCcw, Trash2 } from "lucide-react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { dateTime, number, t } from "@/i18n";
import { useBin } from "./api";
import { numberLabel } from "./labels";

/** Archived items or Trash, each item restorable; Trash can also be emptied. */
export function BinPage({ which }: { which: "archived" | "trash" }) {
  const bin = useBin(which);
  const items = bin.list.data ?? [];
  const trash = which === "trash";
  return (
    <div className="flex max-w-3xl flex-col gap-4 p-4">
      <div className="flex items-start gap-3">
        <p className="flex-1 text-sm text-ink-muted">
          {trash ? t("work.bin.trashNote", { days: number(30) }) : t("work.bin.archiveNote")}
        </p>
        {trash && items.length > 0 && (
          <AlertDialog>
            <AlertDialogTrigger asChild>
              <Button size="sm" variant="outline" className="text-fault">
                {t("work.bin.empty")}
              </Button>
            </AlertDialogTrigger>
            <AlertDialogContent>
              <AlertDialogHeader>
                <AlertDialogTitle>{t("work.bin.empty")}</AlertDialogTitle>
                <AlertDialogDescription>
                  {t("work.bin.confirmEmpty", { count: number(items.length) })}
                </AlertDialogDescription>
              </AlertDialogHeader>
              <AlertDialogFooter>
                <AlertDialogCancel>{t("work.panel.cancel")}</AlertDialogCancel>
                <AlertDialogAction onClick={() => bin.empty.mutate()}>
                  {t("work.bin.empty")}
                </AlertDialogAction>
              </AlertDialogFooter>
            </AlertDialogContent>
          </AlertDialog>
        )}
      </div>
      {bin.list.isPending ? (
        <p role="status" className="text-sm text-ink-muted">
          {t("work.page.reading")}
        </p>
      ) : items.length === 0 ? (
        <p className="text-sm text-ink-muted">
          {trash ? t("work.bin.trashEmpty") : t("work.bin.archiveEmpty")}
        </p>
      ) : (
        <ul
          aria-label={trash ? t("work.sidebar.trash") : t("work.sidebar.archives")}
          className="flex flex-col gap-2"
        >
          {items.map((item) => (
            <li
              key={item.id}
              className="flex items-center gap-3 rounded-md border border-line px-3 py-2"
            >
              <span className="text-sm text-ink-muted tabular-nums">
                {numberLabel(item.number)}
              </span>
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="truncate text-sm">{item.title}</span>
                <span className="text-xs text-ink-faint">
                  {trash
                    ? t("work.bin.deletedOn", { date: dateTime(Number(item.updated_at)) })
                    : t("work.bin.archivedOn", { date: dateTime(Number(item.updated_at)) })}
                </span>
              </span>
              <Button
                size="sm"
                variant="outline"
                className="gap-1.5"
                onClick={() => bin.restore.mutate(item.id)}
              >
                <RotateCcw aria-hidden />
                {t("work.bin.restore")}
              </Button>
              {trash && (
                <Button
                  size="icon-sm"
                  variant="ghost"
                  aria-label={`${t("work.bin.forget")} ${numberLabel(item.number)}`}
                  onClick={() => bin.forget.mutate(item.id)}
                >
                  <Trash2 />
                </Button>
              )}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

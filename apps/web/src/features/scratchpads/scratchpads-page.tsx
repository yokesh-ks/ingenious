import { Link, useNavigate } from "@tanstack/react-router";
import { FilePlus2, NotebookPen } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { relative, t } from "@/i18n";
import { useCreateScratchpad, useScratchpads } from "./api";
import { createRequest, TEMPLATES } from "./templates";

/** Every scratchpad, newest first, and the templates to start one from. */
export function ScratchpadsPage() {
  const list = useScratchpads();
  const create = useCreateScratchpad();
  const navigate = useNavigate();
  const pads = (list.data ?? []).toSorted((a, b) => b.updated_at - a.updated_at);
  return (
    <div className="mx-auto flex w-full max-w-4xl flex-col gap-6 px-6 py-8">
      <header>
        <h1 className="text-[length:var(--text-xl)] font-semibold">{t("scratchpad.heading")}</h1>
        <p className="mt-1 text-sm text-ink-muted">{t("scratchpad.description")}</p>
      </header>
      <section aria-labelledby="templates-heading" className="flex flex-col gap-2">
        <h2 id="templates-heading" className="text-sm font-medium text-ink-muted">
          {t("scratchpad.templates.heading")}
        </h2>
        <div className="flex flex-wrap gap-2">
          {TEMPLATES.map((template) => (
            <Button
              key={template.id}
              variant="outline"
              className="gap-2"
              disabled={create.isPending}
              onClick={() =>
                create.mutate(createRequest(template), {
                  onSuccess: (pad) =>
                    void navigate({ to: "/chat/scratchpads/$id", params: { id: pad.id } }),
                })
              }
            >
              <FilePlus2 aria-hidden className="size-4" />
              {t(template.name)}
            </Button>
          ))}
        </div>
        {create.error && (
          <p role="alert" className="text-sm text-fault">
            {create.error.message}
          </p>
        )}
      </section>
      <section aria-label={t("scratchpad.heading")}>
        {list.isPending ? (
          <div className="grid gap-3 sm:grid-cols-2">
            <Skeleton className="h-24" />
            <Skeleton className="h-24" />
          </div>
        ) : pads.length === 0 ? (
          <p className="text-sm text-ink-muted">{t("scratchpad.none")}</p>
        ) : (
          <ul className="grid gap-3 sm:grid-cols-2">
            {pads.map((pad) => (
              <li key={pad.id}>
                <Link
                  to="/chat/scratchpads/$id"
                  params={{ id: pad.id }}
                  className="flex h-full flex-col gap-1.5 rounded-lg border border-line bg-surface p-4 hover:border-line-strong"
                >
                  <span className="flex items-center gap-2 font-medium">
                    <NotebookPen aria-hidden className="size-4 text-ink-muted" />
                    {pad.title || t("scratchpad.untitled")}
                  </span>
                  <span className="line-clamp-2 text-sm text-ink-muted">{pad.body}</span>
                  <span className="mt-auto text-xs text-ink-faint">{relative(pad.updated_at)}</span>
                </Link>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

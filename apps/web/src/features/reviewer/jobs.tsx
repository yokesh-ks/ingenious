import { Copy, ExternalLink, RotateCcw } from "lucide-react";
import { useMemo, useState } from "react";
import { DataTable, dataColumns } from "@/components/data-table";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Spinner } from "@/components/ui/spinner";
import { money, number, relative, t, tn } from "@/i18n";
import { cn } from "@/lib/utils";
import { usePlatform } from "@/platform";
import type { ReviewJob } from "@/protocol";
import { formatMs } from "../insights/model";
import { useJob, useJobs } from "./api";
import { severityLabel, severityTone, stateLabel, triggerLabel, verdictLabel } from "./labels";

const columns = dataColumns<ReviewJob>();
const columnList = [
  columns.accessor((j) => `${j.repo} #${j.number}: ${j.title}`, {
    id: "pull",
    header: t("web.reviewer.pullRequest"),
    cell: (c) => (
      <span className="flex min-w-0 flex-col">
        <span className="max-w-[28rem] truncate font-medium">
          {t("reviewer.jobs.pull", {
            repo: c.row.original.repo,
            number: String(c.row.original.number),
            title: c.row.original.title,
          })}
        </span>
        <span className="text-xs text-ink-muted">
          {t("reviewer.jobs.author", { author: c.row.original.author })}
        </span>
      </span>
    ),
  }),
  columns.accessor("repo", { header: t("reviewer.jobs.repository") }),
  columns.accessor("trigger", {
    header: t("web.reviewer.trigger"),
    cell: (c) => triggerLabel(c.getValue()),
  }),
  columns.accessor("state", {
    header: t("reviewer.jobs.status"),
    cell: (c) => {
      const job = c.row.original;
      return (
        <span
          className={cn(
            job.state === "failed" && "text-fault",
            job.state === "running" && "text-live",
          )}
        >
          {job.state === "done" && job.verdict
            ? t("reviewer.jobs.outcome", {
                verdict: verdictLabel(job.verdict),
                findings: tn("reviewer.jobs.findings", Number(job.findings)),
              })
            : stateLabel(job.state)}
        </span>
      );
    },
  }),
  columns.accessor((j) => j.model ?? "", {
    id: "model",
    header: t("reviewer.detail.model"),
    cell: (c) =>
      c.getValue() || <span className="text-ink-faint">{t("reviewer.jobs.noModel")}</span>,
  }),
  columns.accessor((j) => Number(j.created_at), {
    id: "created",
    header: t("web.bots.when"),
    cell: (c) => relative(c.getValue()),
  }),
];

function Detail({ id, onClose }: { id: string; onClose: () => void }) {
  const { detail, retry } = useJob(id);
  const platform = usePlatform();
  const data = detail.data;
  const job = data?.job;
  return (
    <Sheet open onOpenChange={(open) => !open && onClose()}>
      <SheetContent className="w-full overflow-y-auto sm:max-w-2xl">
        {!data || !job ? (
          <p role="status" className="flex items-center gap-2 p-6 text-sm text-ink-muted">
            <Spinner />
            {t("reviewer.detail.reading")}
          </p>
        ) : (
          <>
            <SheetHeader>
              <SheetTitle>
                {t("reviewer.jobs.pull", {
                  repo: job.repo,
                  number: String(job.number),
                  title: job.title,
                })}
              </SheetTitle>
              <SheetDescription>
                {triggerLabel(job.trigger)} · {stateLabel(job.state)}
              </SheetDescription>
            </SheetHeader>
            <div className="flex flex-col gap-5 px-4 pb-6">
              <div className="flex flex-wrap gap-2">
                <Button asChild size="sm" variant="outline" className="gap-1.5">
                  <a href={job.url} target="_blank" rel="noopener noreferrer">
                    <ExternalLink aria-hidden />
                    {t("reviewer.detail.openPull")}
                  </a>
                </Button>
                {job.review_url && (
                  <Button asChild size="sm" variant="outline" className="gap-1.5">
                    <a href={job.review_url} target="_blank" rel="noopener noreferrer">
                      <ExternalLink aria-hidden />
                      {t("reviewer.detail.openReview")}
                    </a>
                  </Button>
                )}
                {(job.state === "failed" || job.state === "done") && (
                  <Button
                    size="sm"
                    variant="outline"
                    className="gap-1.5"
                    onClick={() => retry.mutate()}
                    disabled={retry.isPending}
                  >
                    <RotateCcw aria-hidden />
                    {job.state === "failed"
                      ? t("reviewer.detail.retry")
                      : t("reviewer.detail.rerun")}
                  </Button>
                )}
                <Button
                  size="sm"
                  variant="ghost"
                  className="gap-1.5"
                  onClick={() => void platform.copyText(data.log)}
                >
                  <Copy aria-hidden />
                  {t("reviewer.detail.copyLogs")}
                </Button>
              </div>
              {retry.isSuccess && (
                <p className="text-sm text-done">{t("reviewer.detail.queued")}</p>
              )}
              {job.summary && <p className="text-sm whitespace-pre-wrap">{job.summary}</p>}
              {job.error && (
                <div className="flex flex-col gap-1 rounded-md bg-fault-wash p-3 text-sm">
                  <span className="font-medium text-fault">{t("reviewer.detail.failure")}</span>
                  <span>{job.error}</span>
                </div>
              )}
              <dl className="grid grid-cols-2 gap-3 text-sm sm:grid-cols-4">
                <div>
                  <dt className="text-xs text-ink-muted">{t("reviewer.detail.model")}</dt>
                  <dd>{job.model ?? t("reviewer.detail.unknown")}</dd>
                </div>
                <div>
                  <dt className="text-xs text-ink-muted">{t("reviewer.detail.duration")}</dt>
                  <dd>
                    {data.duration_ms === null
                      ? t("reviewer.detail.unknown")
                      : formatMs(Number(data.duration_ms), number)}
                  </dd>
                </div>
                <div>
                  <dt className="text-xs text-ink-muted">{t("reviewer.detail.tokens")}</dt>
                  <dd>
                    {data.input_tokens === null
                      ? t("reviewer.detail.unknown")
                      : t("reviewer.detail.tokensValue", {
                          input: number(Number(data.input_tokens)),
                          output: number(Number(data.output_tokens ?? 0)),
                        })}
                  </dd>
                </div>
                <div>
                  <dt className="text-xs text-ink-muted">{t("reviewer.detail.cost")}</dt>
                  <dd>
                    {data.cost_usd === null
                      ? t("reviewer.detail.unknown")
                      : money(data.cost_usd, "USD")}
                  </dd>
                </div>
              </dl>
              <section aria-label={t("reviewer.detail.findings")} className="flex flex-col gap-3">
                <h3 className="text-sm font-medium">{t("reviewer.detail.findings")}</h3>
                {data.findings.length === 0 ? (
                  <p className="text-sm text-ink-muted">{t("reviewer.detail.noFindings")}</p>
                ) : (
                  data.findings.map((f) => (
                    <article
                      key={`${f.path}:${f.line}:${f.title}`}
                      className="flex flex-col gap-2 rounded-md border border-line p-3"
                    >
                      <div className="flex items-center gap-2">
                        <Badge variant="secondary" className={severityTone[f.severity]}>
                          {severityLabel(f.severity)}
                        </Badge>
                        <span className="flex-1 text-sm font-medium">{f.title}</span>
                        {f.inline && (
                          <span className="text-xs text-ink-faint">
                            {t("reviewer.detail.inline")}
                          </span>
                        )}
                      </div>
                      {f.path && (
                        <span className="font-mono text-xs text-ink-muted">
                          {f.path}
                          {f.line ? `:${f.line}` : ""}
                        </span>
                      )}
                      <p className="text-sm whitespace-pre-wrap">{f.body}</p>
                      {f.excerpt.length > 0 && (
                        <pre className="overflow-auto rounded bg-surface-sunken p-2 font-mono text-xs">
                          {f.excerpt.join("\n")}
                        </pre>
                      )}
                    </article>
                  ))
                )}
              </section>
              <details className="text-sm">
                <summary className="cursor-pointer text-ink-muted">
                  {t("reviewer.detail.log")}
                </summary>
                <pre className="mt-2 max-h-96 overflow-auto rounded bg-surface-sunken p-2 font-mono text-xs whitespace-pre-wrap">
                  {data.log}
                </pre>
              </details>
            </div>
          </>
        )}
      </SheetContent>
    </Sheet>
  );
}

/** Every review job in the data table; a row opens its detail. */
export function Jobs() {
  const jobs = useJobs();
  const [open, setOpen] = useState<string | null>(null);
  const list = jobs.data;
  const repos = useMemo(
    () => [...new Set((list ?? []).map((j) => j.repo))].map((r) => ({ value: r, label: r })),
    [list],
  );
  return (
    <div className="flex flex-col gap-3 p-4">
      <DataTable
        data={list ?? []}
        columns={columnList}
        getRowId={(j) => j.id}
        label={t("reviewer.jobs.title")}
        loading={jobs.isPending}
        empty={t("reviewer.jobs.none")}
        searchPlaceholder={t("web.reviewer.searchJobs")}
        facets={[
          { columnId: "repo", title: t("reviewer.jobs.repository"), options: repos },
          {
            columnId: "state",
            title: t("reviewer.jobs.status"),
            options: (["queued", "running", "done", "failed"] as const).map((s) => ({
              value: s,
              label: stateLabel(s),
            })),
          },
        ]}
        onRowClick={(job) => setOpen(job.id)}
        pageSizes={[50, 100, 200]}
      />
      {open && <Detail id={open} onClose={() => setOpen(null)} />}
    </div>
  );
}

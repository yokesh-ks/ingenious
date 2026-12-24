import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import { DataTable, dataColumns } from "@/components/data-table";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Textarea } from "@/components/ui/textarea";
import { hostKeys, useHost } from "@/host";
import { dateTime, relative, t, tn } from "@/i18n";
import { cn } from "@/lib/utils";
import type { SecurityFinding, WorkItem } from "@/protocol";
import {
  SEVERITIES,
  severityRank,
  shortName,
  useBotAccess,
  useFindingActions,
  useFindings,
} from "./api";
import { UpgradeBanner } from "./bot";
import { severityDot, severityLabel, STATUSES, statusLabel } from "./labels";

const columns = dataColumns<SecurityFinding>();

function SeverityTag({ severity }: { severity: string }) {
  return (
    <span className="inline-flex items-center gap-1.5 text-xs font-medium">
      <span aria-hidden className={cn("size-2 rounded-full", severityDot(severity))} />
      {severityLabel(severity)}
    </span>
  );
}

const packageLine = (f: SecurityFinding) =>
  f.package && f.version
    ? t("security.finding.package", { package: f.package, version: f.version })
    : f.package;

const columnList = [
  columns.accessor("severity", {
    header: t("web.security.severity"),
    cell: (c) => <SeverityTag severity={c.getValue()} />,
    sortFn: (a: { original: SecurityFinding }, b: { original: SecurityFinding }) =>
      severityRank(a.original.severity) - severityRank(b.original.severity),
    filterFn: "oneOf",
  }),
  columns.accessor("title", {
    header: t("web.security.finding"),
    cell: (c) => (
      <span className="flex min-w-0 flex-col">
        <span className="max-w-[30rem] truncate font-medium">{c.getValue()}</span>
        {(packageLine(c.row.original) || c.row.original.advisory) && (
          <span className="text-xs text-ink-muted">
            {[packageLine(c.row.original), c.row.original.advisory].filter(Boolean).join(" ")}
          </span>
        )}
      </span>
    ),
  }),
  columns.accessor((f) => shortName(f.repo), {
    id: "repo",
    header: t("security.scan.repository"),
    filterFn: "oneOf",
  }),
  columns.accessor("scanner", { header: t("web.security.scanner"), filterFn: "oneOf" }),
  columns.accessor("status", {
    header: t("security.filter.status"),
    cell: (c) => <Badge variant="outline">{statusLabel(c.getValue())}</Badge>,
  }),
  columns.accessor("updated_at", {
    header: t("web.security.seen"),
    cell: (c) => <span className="text-xs text-ink-muted">{relative(c.getValue())}</span>,
  }),
];

function useAllWorkItems() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("work-items", { all: true }),
    queryFn: () => host.get<WorkItem[]>("/api/work-items"),
  });
}

function Detail({ finding, onClose }: { finding: SecurityFinding; onClose: () => void }) {
  const actions = useFindingActions(finding.id);
  const bot = useBotAccess();
  const items = useAllWorkItems();
  const navigate = useNavigate();
  const [reason, setReason] = useState("");
  const [chosen, setChosen] = useState("");
  const locked = bot.access.data ? !bot.access.data.unlocked : false;
  const linked = items.data?.find((i) => i.id === finding.work_item_id);
  const busy =
    actions.setStatus.isPending ||
    actions.link.isPending ||
    actions.fix.isPending ||
    bot.ask.isPending;
  const failure = [actions.setStatus, actions.link, actions.fix, bot.ask].find(
    (m) => m.error,
  )?.error;
  const triage = (status: string) =>
    actions.setStatus.mutate(
      { status, reason: reason.trim() || null },
      { onSuccess: () => setReason("") },
    );
  return (
    <Sheet open onOpenChange={(open) => !open && onClose()}>
      <SheetContent
        className="flex w-full flex-col gap-0 overflow-y-auto sm:max-w-xl"
        aria-label={t("security.detail.label")}
      >
        <SheetHeader>
          <div className="flex items-center gap-2">
            <SeverityTag severity={finding.severity} />
            {finding.status !== "open" && (
              <Badge variant="outline">{statusLabel(finding.status)}</Badge>
            )}
          </div>
          <SheetTitle>{finding.title}</SheetTitle>
          <SheetDescription>
            {t("security.detail.where", {
              repo: shortName(finding.repo),
              scanner: finding.scanner,
            })}
          </SheetDescription>
        </SheetHeader>
        <div className="flex flex-col gap-5 px-4 pb-6">
          {finding.detail && <p className="text-sm whitespace-pre-wrap">{finding.detail}</p>}
          <dl className="grid grid-cols-[8rem_1fr] gap-x-3 gap-y-1.5 text-sm">
            {packageLine(finding) && (
              <>
                <dt className="text-ink-muted">{t("security.detail.package")}</dt>
                <dd>{packageLine(finding)}</dd>
              </>
            )}
            {finding.advisory && (
              <>
                <dt className="text-ink-muted">{t("security.detail.advisory")}</dt>
                <dd>{finding.advisory}</dd>
              </>
            )}
            {finding.fix && (
              <>
                <dt className="text-ink-muted">{t("security.detail.fix")}</dt>
                <dd>{finding.fix}</dd>
              </>
            )}
            {finding.path && (
              <>
                <dt className="text-ink-muted">{t("web.security.location")}</dt>
                <dd className="font-mono text-xs">
                  {finding.line ? `${finding.path}:${finding.line}` : finding.path}
                </dd>
              </>
            )}
            <dt className="text-ink-muted">{t("security.detail.firstSeen")}</dt>
            <dd>{dateTime(finding.created_at)}</dd>
          </dl>
          {finding.status_reason && (
            <p className="text-sm text-ink-muted">
              {t("security.detail.reason", { reason: finding.status_reason })}
            </p>
          )}
          <section aria-label={t("security.detail.fixLabel")} className="flex flex-col gap-2">
            <h3 className="font-medium">{t("security.detail.fixLabel")}</h3>
            <p className="text-sm text-ink-muted">{t("security.detail.fixAbout")}</p>
            <div className="flex flex-wrap gap-2">
              <Button
                disabled={busy}
                onClick={() =>
                  actions.fix.mutate(undefined, {
                    onSuccess: (started) => {
                      if (started.project_id)
                        void navigate({
                          to: "/repositories/$id/sessions/$sessionId",
                          params: { id: started.project_id, sessionId: started.session_id },
                        });
                    },
                  })
                }
              >
                {t("security.detail.fixWithIngenious")}
              </Button>
              <Button
                variant="outline"
                disabled={busy || locked}
                onClick={() =>
                  bot.ask.mutate(
                    { repo: null, finding_id: finding.id },
                    { onSuccess: (b) => void navigate({ to: "/bots/$id", params: { id: b.id } }) },
                  )
                }
              >
                {t("security.detail.askBot")}
              </Button>
            </div>
            <p className="text-xs text-ink-faint">{t("security.detail.askBotAbout")}</p>
            {locked && <UpgradeBanner />}
          </section>
          <section aria-label={t("security.detail.triage")} className="flex flex-col gap-2">
            <h3 className="font-medium">{t("security.detail.triage")}</h3>
            {finding.status === "open" ? (
              <>
                <Label htmlFor="finding-reason">{t("security.detail.reasonLabel")}</Label>
                <Textarea
                  id="finding-reason"
                  rows={2}
                  placeholder={t("security.detail.reasonHint")}
                  value={reason}
                  onChange={(e) => setReason(e.target.value)}
                />
                <div className="flex gap-2">
                  <Button variant="outline" disabled={busy} onClick={() => triage("dismissed")}>
                    {t("security.detail.dismiss")}
                  </Button>
                  <Button
                    variant="outline"
                    disabled={busy}
                    onClick={() => triage("false_positive")}
                  >
                    {t("security.detail.falsePositive")}
                  </Button>
                </div>
              </>
            ) : (
              <Button
                variant="outline"
                className="self-start"
                disabled={busy}
                onClick={() => triage("open")}
              >
                {t("security.detail.reopen")}
              </Button>
            )}
          </section>
          <section aria-label={t("security.detail.workItem")} className="flex flex-col gap-2">
            <h3 className="font-medium">{t("security.detail.workItem")}</h3>
            {finding.work_item_id ? (
              linked ? (
                <p className="flex flex-wrap items-center gap-2 text-sm">
                  {t("security.detail.linked", {
                    number: String(linked.number),
                    title: linked.title,
                  })}
                  <Link to="/work" className="text-cobalt underline-offset-2 hover:underline">
                    {t("security.detail.openWork")}
                  </Link>
                </p>
              ) : (
                <p className="text-sm text-ink-muted">{t("security.detail.linkedUnknown")}</p>
              )
            ) : (
              <div className="flex flex-wrap items-center gap-2">
                <Button size="sm" disabled={busy} onClick={() => actions.link.mutate(null)}>
                  {t("security.detail.createItem")}
                </Button>
                <Select value={chosen} onValueChange={setChosen}>
                  <SelectTrigger
                    size="sm"
                    aria-label={t("security.detail.pickItem")}
                    className="w-60"
                  >
                    <SelectValue placeholder={t("security.detail.pickItem")} />
                  </SelectTrigger>
                  <SelectContent>
                    {(items.data ?? []).map((i) => (
                      <SelectItem key={i.id} value={i.id}>
                        {t("security.detail.itemOption", {
                          number: String(i.number),
                          title: i.title,
                        })}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
                <Button
                  size="sm"
                  variant="outline"
                  disabled={busy || !chosen}
                  onClick={() => actions.link.mutate(chosen)}
                >
                  {t("security.detail.linkItem")}
                </Button>
              </div>
            )}
          </section>
          {failure && (
            <p role="alert" className="text-sm text-fault">
              {failure.message}
            </p>
          )}
        </div>
      </SheetContent>
    </Sheet>
  );
}

/** Findings or threats in the data table, filtered by severity and status, with triage in a sheet. */
export function Findings({ threats }: { threats: boolean }) {
  const [status, setStatus] = useState<string>("open");
  const [open, setOpen] = useState<string | null>(null);
  const list = useFindings(threats, status);
  const data = list.data;
  const sorted = useMemo(
    () =>
      (data ?? []).toSorted(
        (a, b) =>
          severityRank(a.severity) - severityRank(b.severity) || b.updated_at - a.updated_at,
      ),
    [data],
  );
  const facet = (key: "repo" | "scanner") =>
    [...new Set(sorted.map((f) => (key === "repo" ? shortName(f.repo) : f.scanner)))].map((v) => ({
      value: v,
      label: v,
    }));
  const selected = sorted.find((f) => f.id === open);
  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center gap-2">
        <Label htmlFor="finding-status" className="text-sm">
          {t("security.filter.status")}
        </Label>
        <Select value={status} onValueChange={setStatus}>
          <SelectTrigger id="finding-status" size="sm" className="w-40">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {STATUSES.map((s) => (
              <SelectItem key={s} value={s}>
                {statusLabel(s)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        {data && data.length > 0 && (
          <span className="text-sm text-ink-muted">
            {tn("security.finding.count", data.length)}
          </span>
        )}
      </div>
      <DataTable
        data={sorted}
        columns={columnList}
        getRowId={(f) => f.id}
        label={threats ? t("security.section.threats") : t("security.section.findings")}
        loading={list.isPending}
        empty={
          status === "open"
            ? threats
              ? t("security.empty.threats")
              : t("security.empty.findings")
            : t("security.filter.none")
        }
        searchPlaceholder={t("web.security.search")}
        facets={[
          {
            columnId: "severity",
            title: t("web.security.severity"),
            options: SEVERITIES.map((s) => ({ value: s, label: severityLabel(s) })),
          },
          { columnId: "repo", title: t("security.scan.repository"), options: facet("repo") },
          { columnId: "scanner", title: t("web.security.scanner"), options: facet("scanner") },
        ]}
        onRowClick={(f) => setOpen(f.id)}
        pageSizes={[50, 100, 200]}
      />
      {selected && <Detail finding={selected} onClose={() => setOpen(null)} />}
    </div>
  );
}

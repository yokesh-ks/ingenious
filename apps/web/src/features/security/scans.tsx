import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Spinner } from "@/components/ui/spinner";
import { relative, t, tn } from "@/i18n";
import { cn } from "@/lib/utils";
import type { Project, SecurityScan } from "@/protocol";
import { useRepositories } from "../onboarding/api";
import { isLiveScan, shortName, useScans } from "./api";
import { SCAN_KINDS, scanKindLabel, scanStateLabel, stateTone } from "./labels";

/** The repository picker every security form shares. */
export function RepoPick({
  id,
  projects,
  value,
  onChange,
}: {
  id: string;
  projects: Project[];
  value: string;
  onChange: (id: string) => void;
}) {
  return (
    <Select value={value} onValueChange={onChange}>
      <SelectTrigger id={id} className="w-56">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {projects.map((p) => (
          <SelectItem key={p.id} value={p.id}>
            {p.name}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

export function StateBadge({ state, label }: { state: string; label: string }) {
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-xs font-medium",
        stateTone(state),
      )}
    >
      {label}
    </span>
  );
}

function StartScan({ projects }: { projects: Project[] }) {
  const { start } = useScans();
  const [project, setProject] = useState(projects[0]?.id ?? "");
  const [branch, setBranch] = useState("");
  const [kind, setKind] = useState<string>("dependencies");
  if (projects.length === 0)
    return <p className="text-sm text-ink-muted">{t("security.scan.noRepositories")}</p>;
  return (
    <form
      aria-label={t("security.scan.start")}
      className="flex flex-wrap items-end gap-3 rounded-lg border border-line p-4"
      onSubmit={(e) => {
        e.preventDefault();
        start.mutate(
          { project_id: project, branch: branch.trim() || null, kind },
          { onSuccess: () => setBranch("") },
        );
      }}
    >
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="scan-repo">{t("security.scan.repository")}</Label>
        <RepoPick id="scan-repo" projects={projects} value={project} onChange={setProject} />
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="scan-branch">{t("security.scan.branch")}</Label>
        <Input
          id="scan-branch"
          placeholder={t("security.scan.workingCopy")}
          value={branch}
          onChange={(e) => setBranch(e.target.value)}
          className="w-44"
        />
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="scan-kind">{t("security.scan.type")}</Label>
        <Select value={kind} onValueChange={setKind}>
          <SelectTrigger id="scan-kind" className="w-40">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {SCAN_KINDS.map((k) => (
              <SelectItem key={k} value={k}>
                {scanKindLabel(k)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
      <Button type="submit" disabled={start.isPending || !project}>
        {start.isPending ? t("security.scan.starting") : t("security.scan.start")}
      </Button>
      {start.error && (
        <p role="alert" className="w-full text-sm text-fault">
          {start.error.message}
        </p>
      )}
    </form>
  );
}

function ScanRow({ scan, project }: { scan: SecurityScan; project?: string }) {
  return (
    <li className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-md border border-line px-3 py-2">
      <span className="font-medium">{shortName(scan.repo)}</span>
      <span className="text-xs text-ink-muted">
        {scan.branch ?? t("security.scan.workingCopy")}
      </span>
      <span className="text-xs text-ink-muted">{scanKindLabel(scan.kind)}</span>
      <StateBadge state={scan.state} label={scanStateLabel(scan.state)} />
      {isLiveScan(scan) && <Spinner className="size-3.5" aria-hidden />}
      {scan.state === "done" && (
        <span className="text-sm text-ink-muted">
          {tn("security.scan.findings", scan.findings)}
        </span>
      )}
      <span className="ml-auto text-xs text-ink-faint">{relative(scan.created_at)}</span>
      {project && scan.session_id && (
        <Link
          to="/repositories/$id/sessions/$sessionId"
          params={{ id: project, sessionId: scan.session_id }}
          className="text-sm text-cobalt underline-offset-2 hover:underline"
        >
          {t("security.scan.openSession")}
        </Link>
      )}
      {scan.error && <p className="w-full text-sm text-fault">{scan.error}</p>}
    </li>
  );
}

/** Start dependency, secret and code scans and follow them as they run. */
export function Scans() {
  const { list } = useScans();
  const repos = useRepositories();
  const projects = (repos.data ?? []).filter((p) => !p.missing);
  const scans = list.data ?? [];
  return (
    <div className="flex flex-col gap-4">
      {repos.data && <StartScan projects={projects} />}
      {list.isPending ? (
        <p role="status" className="text-sm text-ink-muted">
          {t("common.loading")}
        </p>
      ) : scans.length === 0 ? (
        <p className="rounded-lg border border-dashed border-line-strong p-6 text-center text-sm text-ink-muted">
          {t("security.empty.scans")}
        </p>
      ) : (
        <ul aria-label={t("security.section.scans")} className="flex flex-col gap-2">
          {scans.map((s) => (
            <ScanRow key={s.id} scan={s} project={projects.find((p) => p.path === s.repo)?.id} />
          ))}
        </ul>
      )}
    </div>
  );
}

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { hostKeys, useHost } from "@/host";
import { t } from "@/i18n";
import type { ApprovalMode, SessionDefaults, WorkMode } from "@/protocol";
import { toggledToolsets, toolsetOn, useModelCatalog, useToolsets } from "../session/composer/api";
import { Problem, Reading, Saved } from "./parts";

const DEFAULT = "__default__";
const MODES: Array<[ApprovalMode, () => string]> = [
  ["ask", () => t("lib.approvalMode.ask")],
  ["auto_edit", () => t("lib.approvalMode.autoEdit")],
  ["full_auto", () => t("lib.approvalMode.fullAuto")],
];

function Editor({ saved }: { saved: SessionDefaults }) {
  const host = useHost();
  const queries = useQueryClient();
  const catalog = useModelCatalog();
  const toolsets = useToolsets();
  const [value, setValue] = useState(saved);
  const save = useMutation({
    mutationFn: (body: SessionDefaults) =>
      host.put<SessionDefaults>("/api/settings/defaults", body),
    onSuccess: (next) => queries.setQueryData(hostKeys.detail("settings", "defaults"), next),
  });
  const set = (patch: Partial<SessionDefaults>) => setValue((v) => ({ ...v, ...patch }));
  const models = (catalog.data?.providers ?? []).flatMap((p) =>
    p.models.map((m) => ({
      key: `${p.id}/${m.id}`,
      label: `${p.name} · ${m.name}`,
      provider: p.id,
      model: m.id,
    })),
  );
  const modelKey = value.model ? `${value.model.provider}/${value.model.model}` : DEFAULT;
  return (
    <form
      aria-label={t("settings.sessionDefaultsForm.newSessionDefaults")}
      className="flex flex-col gap-5"
      onSubmit={(e) => {
        e.preventDefault();
        save.mutate(value);
      }}
    >
      <p className="text-sm text-ink-muted">
        {t("settings.sessionDefaultsForm.newSessionsStartWithThese")}
      </p>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="def-model">{t("common.model")}</Label>
        <Select
          value={modelKey}
          onValueChange={(key) => {
            const m = models.find((x) => x.key === key);
            set({
              model: m
                ? { provider: m.provider, model: m.model, effort: value.model?.effort ?? "medium" }
                : null,
            });
          }}
        >
          <SelectTrigger id="def-model" className="w-80">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={DEFAULT}>{t("reviewer.config.useDefault")}</SelectItem>
            {models.map((m) => (
              <SelectItem key={m.key} value={m.key}>
                {m.label}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
      <div className="flex flex-wrap gap-4">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="def-approval">{t("settings.sessionDefaultsForm.approvalMode")}</Label>
          <Select
            value={value.approval_mode}
            onValueChange={(v) => set({ approval_mode: v as ApprovalMode })}
          >
            <SelectTrigger id="def-approval" className="w-48">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {MODES.map(([m, label]) => (
                <SelectItem key={m} value={m}>
                  {label()}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="def-work">{t("settings.sessionDefaultsForm.workMode")}</Label>
          <Select value={value.work_mode} onValueChange={(v) => set({ work_mode: v as WorkMode })}>
            <SelectTrigger id="def-work" className="w-36">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="plan">{t("session.workMode.plan")}</SelectItem>
              <SelectItem value="build">{t("session.workMode.build")}</SelectItem>
            </SelectContent>
          </Select>
          <span className="text-xs text-ink-faint">
            {t("settings.sessionDefaultsForm.workModeHint")}
          </span>
        </div>
      </div>
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 text-sm font-medium">
          {t("settings.sessionDefaultsForm.toolsets")}
        </legend>
        <p className="text-xs text-ink-faint">{t("settings.sessionDefaultsForm.toolsetsHint")}</p>
        <div className="grid gap-2 sm:grid-cols-2">
          {(toolsets.data ?? []).map((set_) => (
            <div key={set_.id} className="flex items-start gap-2">
              <Checkbox
                id={`toolset-${set_.id}`}
                checked={toolsetOn(set_, value.toolsets)}
                onCheckedChange={() =>
                  set({ toolsets: toggledToolsets(toolsets.data ?? [], value.toolsets, set_.id) })
                }
              />
              <Label
                htmlFor={`toolset-${set_.id}`}
                className="flex flex-col items-start gap-0.5 font-normal"
              >
                {set_.name}
                <span className="text-xs text-ink-muted">{set_.description}</span>
              </Label>
            </div>
          ))}
        </div>
      </fieldset>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="def-image">{t("settings.sessionDefaultsForm.backend")}</Label>
        <Input
          id="def-image"
          value={value.docker_image ?? ""}
          placeholder={t("web.settings.imageExample")}
          onChange={(e) => set({ docker_image: e.target.value.trim() || null })}
          className="max-w-xs font-mono"
        />
        <span className="text-xs text-ink-faint">
          {t("settings.sessionDefaultsForm.backendHint")}
        </span>
      </div>
      <div className="flex items-center gap-3">
        <Button type="submit" disabled={save.isPending}>
          {t("settings.sessionDefaultsForm.saveDefaults")}
        </Button>
        <Saved show={save.isSuccess} text={t("settings.sessionDefaultsForm.saved")} />
      </div>
      <Problem error={save.error} />
    </form>
  );
}

/** What new work sessions start with. */
export function Defaults() {
  const host = useHost();
  const saved = useQuery({
    queryKey: hostKeys.detail("settings", "defaults"),
    queryFn: () => host.get<SessionDefaults>("/api/settings/defaults"),
  });
  if (!saved.data) return <Reading text={t("common.loading")} />;
  return <Editor saved={saved.data} />;
}

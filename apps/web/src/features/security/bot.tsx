import { useNavigate } from "@tanstack/react-router";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { t } from "@/i18n";
import { useRepositories } from "../onboarding/api";
import { useBotAccess } from "./api";
import { planLabel } from "./labels";

/** Shown on Free and Starter, where the Security Bot can't be asked anything. */
export function UpgradeBanner() {
  return (
    <div
      role="note"
      className="flex flex-col gap-1 rounded-lg border border-decide/40 bg-decide-wash p-3"
    >
      <p className="text-sm font-medium">{t("security.plan.bannerTitle")}</p>
      <p className="text-sm text-ink-muted">{t("security.plan.banner")}</p>
    </div>
  );
}

/** The plan the developer subscribes to, and a Security Bot per repository. */
export function SecurityBot() {
  const { access, plan, ask } = useBotAccess();
  const repos = useRepositories();
  const navigate = useNavigate();
  const seen = access.data;
  if (access.error)
    return (
      <p role="alert" className="text-sm text-fault">
        {access.error.message}
      </p>
    );
  if (!seen)
    return (
      <p role="status" className="text-sm text-ink-muted">
        {t("common.loading")}
      </p>
    );
  const projects = (repos.data ?? []).filter((p) => !p.missing);
  const busy = plan.isPending || ask.isPending;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="security-plan">{t("security.plan.label")}</Label>
        <Select value={seen.plan} onValueChange={(v) => plan.mutate(v)} disabled={busy}>
          <SelectTrigger id="security-plan" className="w-44">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {seen.plans.map((p) => (
              <SelectItem key={p} value={p}>
                {planLabel(p)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <p className="text-sm text-ink-muted">{t("security.plan.about")}</p>
      </div>
      {!seen.unlocked && <UpgradeBanner />}
      {projects.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("security.bot.noRepositories")}</p>
      ) : (
        <ul aria-label={t("security.section.securityBot")} className="flex flex-col gap-2">
          {projects.map((p) => (
            <li
              key={p.id}
              className="flex items-center gap-3 rounded-md border border-line px-3 py-2"
            >
              <span className="flex-1 font-medium" title={p.path}>
                {p.name}
              </span>
              <Button
                size="sm"
                variant="outline"
                disabled={busy || !seen.unlocked}
                onClick={() =>
                  ask.mutate(
                    { repo: p.path, finding_id: null },
                    { onSuccess: (b) => void navigate({ to: "/bots/$id", params: { id: b.id } }) },
                  )
                }
              >
                {t("security.bot.open")}
              </Button>
            </li>
          ))}
        </ul>
      )}
      {(plan.error ?? ask.error) && (
        <p role="alert" className="text-sm text-fault">
          {(plan.error ?? ask.error)?.message}
        </p>
      )}
    </div>
  );
}

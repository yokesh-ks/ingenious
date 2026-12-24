import { Link } from "@tanstack/react-router";
import { CheckCircle2, Circle, FolderOpen, TriangleAlert } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { LANGUAGES, number, t } from "@/i18n";
import { tRich } from "@/i18n/rich";
import { useLanguage } from "@/i18n/use-language";
import { usePlatform } from "@/platform";
import {
  useConnectProvider,
  useLocalModels,
  useOpenRepository,
  usePrerequisites,
  useProviders,
  useRepositories,
} from "./api";

function Step({
  title,
  done,
  problem,
  children,
}: {
  title: string;
  done: boolean;
  problem?: boolean;
  children: ReactNode;
}) {
  const Icon = problem ? TriangleAlert : done ? CheckCircle2 : Circle;
  return (
    <li className="flex gap-3 p-4">
      <Icon
        className={
          problem ? "size-5 text-fault" : done ? "size-5 text-done" : "size-5 text-ink-faint"
        }
        aria-hidden="true"
      />
      <div className="flex min-w-0 flex-1 flex-col gap-2">
        <h3 className="font-medium">
          {title}
          <span className="sr-only">
            {problem
              ? t("onboarding.onboardingGuide.needsAttention")
              : done
                ? ""
                : t("onboarding.onboardingGuide.toDo")}
          </span>
        </h3>
        {children}
      </div>
    </li>
  );
}

function LanguageStep() {
  const { language, setLanguage } = useLanguage();
  return (
    <Step title={t("onboarding.onboardingGuide.chooseYourLanguage")} done>
      <Select value={language} onValueChange={(id) => void setLanguage(id)}>
        <SelectTrigger
          className="w-56"
          aria-label={t("onboarding.onboardingGuide.chooseYourLanguage")}
        >
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {LANGUAGES.map((l) => (
            <SelectItem key={l.id} value={l.id}>
              {l.name}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <p className="text-sm text-ink-muted">{t("onboarding.onboardingGuide.languageHint")}</p>
    </Step>
  );
}

function PrerequisitesStep() {
  const prerequisites = usePrerequisites();
  const items = prerequisites.data ?? [];
  const problem = items.some((p) => !p.ok);
  return (
    <Step
      title={t("onboarding.onboardingGuide.checkThisMachine")}
      done={items.length > 0 && !problem}
      problem={problem}
    >
      <ul className="flex flex-col gap-1 text-sm">
        {items.map((p) => (
          <li key={p.kind} className={p.ok ? "text-ink-muted" : "text-fault"}>
            {t(
              p.kind === "git" ? "onboarding.prerequisite.git" : "onboarding.prerequisite.sandbox",
            )}
            {t("onboarding.onboardingGuide.colon")}
            {p.detail}
          </li>
        ))}
      </ul>
      {problem && (
        <Button
          variant="outline"
          size="sm"
          className="w-fit"
          onClick={() => void prerequisites.refetch()}
        >
          {t("onboarding.onboardingGuide.checkAgain")}
        </Button>
      )}
    </Step>
  );
}

function ProviderStep() {
  const providers = useProviders();
  const local = useLocalModels();
  const connect = useConnectProvider();
  const [chosen, setChosen] = useState<string>("");
  const [key, setKey] = useState("");
  const list = providers.data ?? [];
  const connected = list.filter((p) => p.source);
  const localReady = Boolean(local.data?.reachable && local.data.models.length > 0);
  const provider = list.find((p) => p.provider === (chosen || list[0]?.provider));
  return (
    <Step
      title={t("onboarding.onboardingGuide.addAModelProvider")}
      done={connected.length > 0 || localReady}
    >
      <p className="text-sm text-ink-muted">
        {t("onboarding.onboardingGuide.theAgentNeedsAModel")}
      </p>
      {connected.length > 0 && (
        <p className="text-sm">
          {t("onboarding.onboardingGuide.connected", {
            value: connected.map((p) => p.name).join(", "),
          })}
        </p>
      )}
      <p className="text-sm text-ink-muted">
        {localReady
          ? t("onboarding.provider.localFound", { count: number(local.data?.models.length ?? 0) })
          : t("onboarding.provider.localMissing")}
      </p>
      {provider && (
        <form
          className="flex flex-wrap items-end gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            connect.mutate({ provider: provider.provider, key });
          }}
        >
          <Select value={provider.provider} onValueChange={setChosen}>
            <SelectTrigger className="w-44" aria-label={t("onboarding.onboardingGuide.providers")}>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {list.map((p) => (
                <SelectItem key={p.provider} value={p.provider}>
                  {p.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Input
            type="password"
            autoComplete="off"
            value={key}
            onChange={(e) => setKey(e.target.value)}
            placeholder={provider.env_var || undefined}
            aria-label={t("onboarding.onboardingGuide.connect", { name: provider.name })}
            className="w-64 font-mono"
          />
          <Button type="submit" disabled={!key || connect.isPending}>
            {t("onboarding.onboardingGuide.connect2")}
          </Button>
        </form>
      )}
      <p role="status" className="text-sm">
        {connect.isPending && t("onboarding.provider.testing", { name: provider?.name ?? "" })}
        {connect.data?.ok && t("onboarding.provider.works", { name: provider?.name ?? "" })}
        {connect.data && !connect.data.ok && (
          <span className="text-fault">
            {t("onboarding.provider.failed", {
              name: provider?.name ?? "",
              reason: connect.data.message ?? "",
            })}
          </span>
        )}
      </p>
    </Step>
  );
}

function RepositoryStep() {
  const repositories = useRepositories();
  const open = useOpenRepository();
  const platform = usePlatform();
  const [path, setPath] = useState("");
  const first = repositories.data?.[0];
  return (
    <Step title={t("onboarding.onboardingGuide.openAProject")} done={Boolean(first)}>
      <p className="text-sm text-ink-muted">{t("onboarding.onboardingGuide.aProjectIsAFolder")}</p>
      {first ? (
        <p className="text-sm">
          {tRich(
            "onboarding.onboardingGuide.firstTaskRunsIn",
            { name: (c) => <strong>{c}</strong> },
            { name: first.name, path: first.path },
          )}
        </p>
      ) : (
        <form
          className="flex flex-wrap items-end gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            if (path) open.mutate(path);
          }}
        >
          <Button
            type="button"
            variant="outline"
            onClick={async () => {
              const picked = await platform.pickFolder();
              if (picked.available && picked.value) open.mutate(picked.value);
            }}
          >
            <FolderOpen />
            {t("onboarding.onboardingGuide.chooseAFolder")}
          </Button>
          <Input
            value={path}
            onChange={(e) => setPath(e.target.value)}
            placeholder={t("onboarding.sample.placeholder")}
            aria-label={t("onboarding.onboardingGuide.folderPath")}
            className="w-72 font-mono"
          />
          <Button type="submit" variant="secondary" disabled={!path || open.isPending}>
            {t("onboarding.sample.open")}
          </Button>
        </form>
      )}
      {open.error && <p className="text-sm text-fault">{open.error.message}</p>}
    </Step>
  );
}

/** First run: what the first task still needs, in order (PRD §21). */
export function OnboardingGuide({ onDismiss }: { onDismiss?: () => void }) {
  const providers = useProviders();
  const local = useLocalModels();
  const repositories = useRepositories();
  const hasProvider =
    (providers.data ?? []).some((p) => p.source) ||
    Boolean(local.data?.reachable && local.data.models.length);
  const repository = repositories.data?.[0];
  const missing = [
    ...(hasProvider ? [] : [t("onboarding.missing.provider")]),
    ...(repository ? [] : [t("onboarding.missing.project")]),
  ];
  return (
    <section
      aria-labelledby="onboarding-title"
      className="mx-auto flex w-full max-w-2xl flex-col gap-6 px-4 py-8"
    >
      <header className="flex items-start gap-3">
        <div className="min-w-0 flex-1">
          <h2 id="onboarding-title" className="text-[length:var(--text-lg)] font-medium">
            {t("onboarding.onboardingGuide.getReadyForYourFirst")}
          </h2>
          <p role="status" className="mt-1 text-sm text-ink-muted">
            {missing.length === 0
              ? t("onboarding.onboardingGuide.everythingIsReadyStartYour")
              : t("onboarding.onboardingGuide.stillNeeds", { missing: missing.join(", ") })}
          </p>
        </div>
        {onDismiss && (
          <Button variant="ghost" size="sm" onClick={onDismiss}>
            {t("onboarding.onboardingGuide.dismissGuide")}
          </Button>
        )}
      </header>
      <ol className="flex flex-col divide-y divide-line rounded-lg border border-line bg-surface">
        <LanguageStep />
        <PrerequisitesStep />
        <ProviderStep />
        <RepositoryStep />
        <Step title={t("onboarding.onboardingGuide.runAFirstTask")} done={false}>
          <p className="text-sm text-ink-muted">
            {t("onboarding.onboardingGuide.startASessionAndAsk")}
          </p>
          {missing.length === 0 && repository ? (
            <Button asChild className="w-fit">
              <Link to="/repositories/$id" params={{ id: repository.id }}>
                {t("onboarding.onboardingGuide.startTheFirstTask")}
              </Link>
            </Button>
          ) : (
            <Badge variant="outline" className="w-fit">
              {t("onboarding.onboardingGuide.addFirst", { missing: missing.join(", ") })}
            </Badge>
          )}
        </Step>
      </ol>
    </section>
  );
}

import { Download, RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n";
import { AccountCard, Summary } from "./accounts";
import { useAccounts, useBoard, useBudget, useHistory, useLocalMemory } from "./api";
import { Board } from "./board";
import { Budget } from "./budget";
import { History } from "./history";
import { Local } from "./local";
import { ModelStatsTable } from "./models";

/** What each provider reports, agent spend against caps, stored history and model statistics. */
export function UsagePage() {
  const { list, refresh, card } = useAccounts();
  const board = useBoard();
  const history = useHistory();
  const budget = useBudget();
  const local = useLocalMemory();
  const accounts = list.data ?? [];
  return (
    <div className="flex h-full min-h-0 flex-col overflow-y-auto">
      <div className="mx-auto flex w-full max-w-6xl flex-col gap-6 px-6 py-6">
        <header className="flex flex-wrap items-start gap-3">
          <div className="flex flex-1 flex-col gap-1">
            <h1 className="text-xl font-medium">{t("layout.section.usage")}</h1>
            <p className="text-sm text-ink-muted">{t("usage.page.about")}</p>
          </div>
          <Button
            variant="outline"
            size="sm"
            className="gap-1.5"
            title={t("usage.card.about")}
            onClick={() => void card()}
          >
            <Download aria-hidden />
            {t("usage.card.download")}
          </Button>
          <Button
            size="sm"
            className="gap-1.5"
            disabled={refresh.isPending}
            onClick={() => refresh.mutate(undefined)}
          >
            <RefreshCw aria-hidden className={refresh.isPending ? "animate-spin" : undefined} />
            {refresh.isPending ? t("usage.page.refreshing") : t("usage.page.refresh")}
          </Button>
        </header>
        {(list.error ?? refresh.error) && (
          <p role="alert" className="text-sm text-fault">
            {(list.error ?? refresh.error)?.message}
          </p>
        )}
        {list.isPending ? (
          <p role="status" className="text-sm text-ink-muted">
            {t("common.loading")}
          </p>
        ) : (
          <>
            <Summary accounts={accounts} />
            <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
              {accounts.map((a) => (
                <AccountCard key={`${a.provider}/${a.account}`} account={a} />
              ))}
            </div>
          </>
        )}
        {board.data && <Board rows={board.data} />}
        {budget.status.data && <Budget status={budget.status.data} />}
        {history.data && <History history={history.data} />}
        <ModelStatsTable />
        {local.data && <Local memory={local.data} />}
      </div>
    </div>
  );
}

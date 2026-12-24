import { Plus, X } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { useHost } from "@/host";
import { number, t } from "@/i18n";
import { type TerminalSocket, TerminalView } from "./terminal-view";

/** Terminals in tabs: each a host PTY, opened with + and closed (and ended on the host) with ×. */
export function TerminalTabs({
  base,
  connect,
}: {
  base: string;
  connect?: (url: string) => TerminalSocket;
}) {
  const host = useHost();
  const [tabs, setTabs] = useState(["1"]);
  const [active, setActive] = useState("1");
  const [next, setNext] = useState(2);
  const open = () => {
    const name = String(next);
    setTabs((list) => [...list, name]);
    setActive(name);
    setNext((n) => n + 1);
  };
  const close = (name: string) => {
    void host.delete(`${base}/terminal?tab=${encodeURIComponent(name)}`).catch(() => undefined);
    const at = tabs.indexOf(name);
    const rest = tabs.filter((tab) => tab !== name);
    setTabs(rest);
    if (active === name) setActive(rest[Math.max(0, at - 1)] ?? rest[0] ?? "");
  };
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div
        role="tablist"
        aria-label={t("workspacePanel.tab.terminal")}
        className="flex items-center gap-1 border-b border-line px-2 py-1"
      >
        {tabs.map((tab) => (
          <div key={tab} className="flex items-center">
            <button
              type="button"
              role="tab"
              aria-selected={tab === active}
              onClick={() => setActive(tab)}
              className="rounded-md px-2 py-1 text-xs aria-selected:bg-surface-raised aria-selected:font-medium"
            >
              {t("workspacePanel.tab.terminalNumber", { number: number(Number(tab)) })}
            </button>
            <Button
              variant="ghost"
              size="icon"
              className="size-5"
              aria-label={t("web.terminal.close", { number: number(Number(tab)) })}
              onClick={() => close(tab)}
            >
              <X aria-hidden className="size-3" />
            </Button>
          </div>
        ))}
        <Button
          variant="ghost"
          size="icon"
          className="size-6"
          aria-label={t("workspacePanel.startPage.newTerminal")}
          onClick={open}
        >
          <Plus aria-hidden className="size-3.5" />
        </Button>
      </div>
      {tabs.map((tab) => (
        <div
          key={tab}
          role="tabpanel"
          hidden={tab !== active}
          className="flex min-h-0 flex-1 flex-col"
        >
          <TerminalView base={base} tab={tab} active={tab === active} connect={connect} />
        </div>
      ))}
      {tabs.length === 0 && (
        <div className="grid flex-1 place-items-center">
          <Button variant="outline" size="sm" className="gap-1.5" onClick={open}>
            <Plus aria-hidden className="size-3.5" />
            {t("workspacePanel.startPage.newTerminal")}
          </Button>
        </div>
      )}
    </div>
  );
}

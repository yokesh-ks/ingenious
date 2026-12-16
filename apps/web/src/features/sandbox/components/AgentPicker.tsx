import { BotIcon, CheckIcon, ChevronDownIcon, TriangleAlertIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { ProjectAgents } from "@/api/types";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n";

interface AgentPickerProps {
  /** The project agent the session acts as; `null` for the default agent. */
  agent: string | null;
  /** The project's agents and broken agent files; `null` while they load. */
  agents: ProjectAgents | null;
  /** Reports the agent chosen, or `null` for the default agent. */
  onChange: (agent: string | null) => void;
  /** True while a turn runs or a change is being saved. */
  disabled?: boolean;
}

/** The project agent the session acts as, changeable from a small menu that
 * lists the project's agents and the agent files that could not be read.
 * Hidden in a project that defines no agent. */
export default function AgentPicker({
  agent,
  agents,
  onChange,
  disabled = false,
}: AgentPickerProps) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const close = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  const listed = agents?.agents ?? [];
  const problems = agents?.problems ?? [];
  if (agent === null && listed.length === 0 && problems.length === 0) return null;

  function choose(next: string | null) {
    setOpen(false);
    if (next !== agent) onChange(next);
  }

  const options = [
    {
      name: null,
      label: t("sandbox.agentPicker.defaultAgent"),
      description: t("sandbox.agentPicker.defaultAgentDescription"),
    },
    ...listed.map((a) => ({
      name: a.name,
      label: a.name,
      description: a.tools ? `${a.description} · ${a.tools.join(", ")}` : a.description,
    })),
  ];
  const label = agent ?? t("sandbox.agentPicker.defaultAgent");

  return (
    <div ref={root} className="relative">
      <Button
        type="button"
        size="sm"
        variant="ghost"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={t("sandbox.agentPicker.agent", { label })}
        disabled={disabled}
        onClick={() => setOpen((o) => !o)}
      >
        <BotIcon aria-hidden />
        <span className="max-w-32 truncate">{label}</span>
        <ChevronDownIcon aria-hidden />
      </Button>
      {open && (
        <div
          role="menu"
          aria-label={t("sandbox.agentPicker.agent2")}
          className="absolute bottom-full left-0 z-10 mb-1 max-h-96 w-72 overflow-y-auto rounded-md border bg-popover p-1 text-popover-foreground shadow-md"
        >
          {options.map((option) => (
            <button
              key={option.name ?? ""}
              type="button"
              role="menuitemradio"
              aria-checked={option.name === agent}
              className="flex w-full items-start gap-2 rounded-sm px-2 py-1.5 text-left text-sm hover:bg-accent hover:text-accent-foreground"
              onClick={() => choose(option.name)}
            >
              <CheckIcon
                aria-hidden
                className={option.name === agent ? "mt-0.5 size-4" : "mt-0.5 size-4 invisible"}
              />
              <span className="flex min-w-0 flex-col">
                <span className="font-medium">{option.label}</span>
                <span className="text-xs text-muted-foreground">{option.description}</span>
              </span>
            </button>
          ))}
          {problems.map((problem) => (
            <button
              key={problem.path}
              type="button"
              role="menuitem"
              disabled
              className="flex w-full items-start gap-2 px-2 py-1.5 text-left text-sm text-muted-foreground"
            >
              <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-destructive" />
              <span className="flex min-w-0 flex-col">
                <span className="font-mono text-xs">{problem.path}</span>
                <span className="text-xs">{problem.error}</span>
              </span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

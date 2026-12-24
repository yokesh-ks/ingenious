import { Badge } from "@/components/ui/badge";
import { t } from "@/i18n";
import type { LocalModelFit, LocalRuntime, MemoryAmount } from "@/protocol";
import { MeterBar } from "./accounts";

/** Bytes in gigabytes, to one decimal place. */
export const gigabytes = (bytes: number) =>
  t("usage.local.gigabytes", { value: (bytes / 1024 ** 3).toFixed(1) });
export const usedShare = (a: MemoryAmount) => (a.total > 0 ? (a.total - a.available) / a.total : 0);

function Memory({ name, amount, shared }: { name: string; amount: MemoryAmount; shared: boolean }) {
  return (
    <div className="flex flex-col gap-1">
      <MeterBar meter={{ label: name, percent: usedShare(amount) * 100, resets_at: null }} />
      <span className="text-xs text-ink-muted">
        {t("usage.local.free", {
          free: gigabytes(amount.available),
          total: gigabytes(amount.total),
        })}
      </span>
      {shared && <span className="text-xs text-ink-faint">{t("usage.local.shared")}</span>}
    </div>
  );
}

function Fit({ fit }: { fit: LocalModelFit }) {
  return (
    <li className="flex flex-wrap items-center gap-2 text-sm">
      <span className="font-mono">{fit.model}</span>
      <span className="text-xs text-ink-muted">
        {t("usage.local.needs", { size: gigabytes(fit.needs) })}
      </span>
      {fit.loaded ? (
        <Badge variant="secondary">{t("usage.local.loaded")}</Badge>
      ) : fit.fits ? (
        <Badge variant="outline" className="text-done">
          {t("usage.local.fits")}
        </Badge>
      ) : (
        <Badge variant="outline" className="text-decide">
          {t("usage.local.tooBig")}
        </Badge>
      )}
    </li>
  );
}

function Runtime({ runtime }: { runtime: LocalRuntime }) {
  if (!runtime.reachable)
    return (
      <p className="text-sm text-ink-muted">
        {t("usage.local.notReachable", { name: runtime.name })}
      </p>
    );
  if (runtime.models.length === 0)
    return (
      <p className="text-sm text-ink-muted">{t("usage.local.noModels", { name: runtime.name })}</p>
    );
  return (
    <div className="flex flex-col gap-1">
      <h3 className="text-sm font-medium">{runtime.name}</h3>
      <ul className="flex flex-col gap-1">
        {runtime.models.map((m) => (
          <Fit key={m.model} fit={m} />
        ))}
      </ul>
    </div>
  );
}

/** This computer's RAM and GPU memory, and which local models fit in it. */
export function Local({ memory }: { memory: import("@/protocol").LocalMemory }) {
  return (
    <section
      aria-label={t("usage.local.title")}
      className="flex flex-col gap-3 rounded-lg border border-line p-4"
    >
      <h2 className="font-medium">{t("usage.local.title")}</h2>
      {memory.ram ? (
        <Memory name={t("usage.local.ram")} amount={memory.ram} shared={false} />
      ) : (
        <p className="text-sm text-ink-muted">{t("usage.local.unknown")}</p>
      )}
      {memory.gpus.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("usage.local.noGpu")}</p>
      ) : (
        memory.gpus.map((g) => (
          <Memory key={g.name} name={g.name} amount={g.memory} shared={g.shared} />
        ))
      )}
      {memory.runtimes.map((r) => (
        <Runtime key={r.provider} runtime={r} />
      ))}
      <p className="text-xs text-ink-faint">{t("usage.local.estimate")}</p>
    </section>
  );
}

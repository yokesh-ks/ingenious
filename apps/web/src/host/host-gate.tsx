import type { ReactNode } from "react";
import { t } from "@/i18n";
import { HostError } from "./client";
import { useHandshake } from "./context";

/** Shows the app once the handshake succeeds, and a clear screen until then. */
export function HostGate({ children }: { children: ReactNode }) {
  const handshake = useHandshake();
  if (handshake.isPending) {
    return (
      <GateScreen title={t("web.host.connecting.title")} body={t("web.host.connecting.body")} />
    );
  }
  if (handshake.isError) {
    const error = handshake.error;
    if (error instanceof HostError && error.kind === "mismatch") {
      return (
        <GateScreen
          title={t("web.host.mismatch.title")}
          body={mismatchText(error)}
          action={{ label: t("web.host.checkAgain"), onClick: () => handshake.refetch() }}
        />
      );
    }
    if (error instanceof HostError && error.status === 401) {
      return <GateScreen title={t("web.host.unpaired.title")} body={t("web.host.unpaired.body")} />;
    }
    return (
      <GateScreen
        title={t("web.host.offline.title")}
        body={t("web.host.offline.body")}
        action={{ label: t("web.host.tryAgain"), onClick: () => handshake.refetch() }}
      />
    );
  }
  return <>{children}</>;
}

function GateScreen({
  title,
  body,
  action,
}: {
  title: string;
  body: string;
  action?: { label: string; onClick: () => void };
}) {
  return (
    <main className="grid min-h-dvh place-items-center bg-background p-8">
      <section aria-live="polite" className="flex max-w-md flex-col items-start gap-3">
        <h1 className="text-[length:var(--text-lg)] font-medium">{title}</h1>
        <p className="text-ink-muted">{body}</p>
        {action && (
          <button
            type="button"
            onClick={action.onClick}
            className="rounded-md bg-primary px-3 py-1.5 text-sm text-primary-foreground"
          >
            {action.label}
          </button>
        )}
      </section>
    </main>
  );
}

function mismatchText(error: HostError): string {
  const m = error.mismatch;
  if (!m) return error.message;
  return m.kind === "host-too-new"
    ? t("web.host.mismatch.hostTooNew", { hostMin: m.hostMin, uiVersion: m.uiVersion })
    : t("web.host.mismatch.hostTooOld", { hostVersion: m.hostVersion, uiMin: m.uiMin });
}

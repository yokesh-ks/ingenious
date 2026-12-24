import type { ReactNode } from "react";
import { HostError } from "./client";
import { useHandshake } from "./context";

/** Shows the app once the handshake succeeds, and a clear screen until then. */
export function HostGate({ children }: { children: ReactNode }) {
  const handshake = useHandshake();
  if (handshake.isPending) {
    return <GateScreen title="Connecting to the host" body="This takes a moment." />;
  }
  if (handshake.isError) {
    const error = handshake.error;
    if (error instanceof HostError && error.kind === "mismatch") {
      return (
        <GateScreen
          title="This app and the host need updating to match"
          body={error.message}
          action={{ label: "Check again", onClick: () => handshake.refetch() }}
        />
      );
    }
    if (error instanceof HostError && error.status === 401) {
      return (
        <GateScreen
          title="This device is not paired with the host"
          body="Open a pairing link from the host's Settings, Pairing page."
        />
      );
    }
    return (
      <GateScreen
        title="The host is not answering"
        body="Start it with `ingenious`, or check that this device can reach it."
        action={{ label: "Try again", onClick: () => handshake.refetch() }}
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

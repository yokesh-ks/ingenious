import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { ServerInfo } from "@/api/types";

/** Which server this page talks to, its version and where its data lives, for
 * reporting a problem (PRD §6.2 Settings). It needs no session or provider. */
export default function ServerSection() {
  const [info, setInfo] = useState<ServerInfo | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api.serverInfo().then(
      (found) => !cancelled && setInfo(found),
      (err: Error) => !cancelled && setError(err.message),
    );
    return () => {
      cancelled = true;
    };
  }, []);

  const unknown = error ? "Unknown" : "Loading…";
  const rows: [string, string][] = [
    // The browser knows this itself, so it shows even when the server does not answer.
    ["Address", window.location.origin],
    ["Version", info?.version ?? unknown],
    ["Data folder", info?.data_dir ?? unknown],
  ];

  return (
    <>
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
      <dl aria-label="Server details" className="flex flex-col gap-3 rounded-lg border p-3">
        {rows.map(([label, value]) => (
          <div key={label} className="flex flex-col gap-0.5">
            <dt className="text-sm text-muted-foreground">{label}</dt>
            <dd className="break-all font-mono text-sm">{value}</dd>
          </div>
        ))}
      </dl>
    </>
  );
}

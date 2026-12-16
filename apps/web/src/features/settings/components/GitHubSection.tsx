import { type FormEvent, useEffect, useState } from "react";
import { api } from "@/api/client";
import type { GitHubConnection } from "@/api/types";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { t } from "@/i18n";
import { tRich } from "@/i18n/rich";

/** The GitHub account git push uses for github.com remotes. */
export default function GitHubSection() {
  const [connection, setConnection] = useState<GitHubConnection | null>(null);
  const [token, setToken] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api.github().then(
      (found) => !cancelled && setConnection(found),
      (err: Error) => !cancelled && setError(err.message),
    );
    return () => {
      cancelled = true;
    };
  }, []);

  async function run(action: () => Promise<GitHubConnection>) {
    setBusy(true);
    setError(null);
    try {
      setConnection(await action());
      setToken("");
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setBusy(false);
    }
  }

  function connect(event: FormEvent) {
    event.preventDefault();
    run(() => api.connectGitHub(token));
  }

  return (
    <section
      aria-label={t("settings.gitHubSection.githubConnection")}
      className="flex flex-col gap-3 rounded-lg border p-3"
    >
      {connection?.connected ? (
        <div className="flex items-center gap-2">
          <span className="text-sm">
            {connection.login
              ? t("settings.gitHubSection.connectedAs", { login: connection.login })
              : t("settings.gitHubSection.connectedToYourAccount")}
          </span>
          <Button
            size="sm"
            variant="ghost"
            className="ml-auto"
            disabled={busy}
            onClick={() => run(() => api.disconnectGitHub())}
          >
            {t("settings.gitHubSection.disconnect")}
          </Button>
        </div>
      ) : (
        connection && (
          <form className="flex flex-col gap-2" onSubmit={connect}>
            <p className="text-sm text-muted-foreground">
              {tRich("settings.gitHubSection.pasteAToken", {
                code: (chunk) => <code>{chunk}</code>,
              })}
            </p>
            <div className="flex gap-2">
              <Input
                type="password"
                autoComplete="off"
                aria-label={t("settings.gitHubSection.githubToken")}
                value={token}
                onChange={(e) => setToken(e.target.value)}
              />
              <Button type="submit" size="sm" disabled={busy || token.trim() === ""}>
                {t("settings.gitHubSection.connectGithub")}
              </Button>
            </div>
          </form>
        )
      )}
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
    </section>
  );
}

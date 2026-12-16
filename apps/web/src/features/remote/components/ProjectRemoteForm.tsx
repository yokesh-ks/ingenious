import { type FormEvent, useEffect, useState } from "react";
import type { ProjectRemote, RemoteCheck } from "@/api/types";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { t } from "@/i18n";
import { remoteApi } from "../api/remote-api";

/** The port an Ingenious server listens on unless told otherwise. */
const DEFAULT_SERVER_PORT = 3000;

/**
 * Points a project at another machine, where an Ingenious server runs, so
 * its new sessions run there (PRD §6.2 Remote execution): the machine as
 * `user@host` for SSH or the `http://` address of its server, the server's
 * port there, and the project's folder there. It can test the connection
 * and make the project run here again.
 */
export default function ProjectRemoteForm({
  projectId,
  projectName,
}: {
  projectId: string;
  projectName: string;
}) {
  const [saved, setSaved] = useState<ProjectRemote | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [target, setTarget] = useState("");
  const [port, setPort] = useState(String(DEFAULT_SERVER_PORT));
  const [path, setPath] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [check, setCheck] = useState<RemoteCheck | null>(null);

  useEffect(() => {
    let cancelled = false;
    remoteApi.projectRemote(projectId).then(
      (remote) => {
        if (cancelled) return;
        setSaved(remote);
        if (remote) {
          setTarget(remote.target);
          setPort(String(remote.server_port));
          setPath(remote.path);
        }
        setLoaded(true);
      },
      (err: Error) => {
        if (cancelled) return;
        setError(err.message);
        setLoaded(true);
      },
    );
    return () => {
      cancelled = true;
    };
  }, [projectId]);

  async function run(action: () => Promise<void>) {
    setBusy(true);
    setError(null);
    try {
      await action();
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setBusy(false);
    }
  }

  function save(event: FormEvent) {
    event.preventDefault();
    void run(async () => {
      const remote = await remoteApi.setProjectRemote(projectId, {
        target: target.trim(),
        server_port: Number(port) || 0,
        path: path.trim(),
      });
      setSaved(remote);
      setCheck(null);
    });
  }

  function test() {
    void run(async () => setCheck(await remoteApi.checkProjectRemote(projectId)));
  }

  function clear() {
    void run(async () => {
      await remoteApi.clearProjectRemote(projectId);
      setSaved(null);
      setCheck(null);
      setTarget("");
      setPort(String(DEFAULT_SERVER_PORT));
      setPath("");
    });
  }

  if (!loaded) return <p className="text-xs text-muted-foreground">{t("common.loading")}</p>;
  const field = (name: string) => `remote-${name}-${projectId}`;

  return (
    <form
      onSubmit={save}
      aria-label={t("remote.projectRemoteForm.remoteMachineFor", { projectName })}
      className="flex flex-col gap-3"
    >
      <p className="text-xs text-muted-foreground">
        {saved
          ? t("remote.projectRemoteForm.newSessionsRunOn", { target: saved.target })
          : t("remote.projectRemoteForm.newSessionsRunOnThis")}
      </p>
      <div className="grid gap-3 sm:grid-cols-[2fr_1fr]">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={field("target")}>{t("remote.projectRemoteForm.machine")}</Label>
          <Input
            id={field("target")}
            value={target}
            onChange={(e) => setTarget(e.target.value)}
            placeholder={t("remote.projectRemoteForm.userHostOrHttpHost")}
            autoComplete="off"
            spellCheck={false}
          />
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={field("port")}>{t("remote.projectRemoteForm.serverPort")}</Label>
          <Input
            id={field("port")}
            type="number"
            min={1}
            max={65535}
            value={port}
            onChange={(e) => setPort(e.target.value)}
          />
        </div>
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor={field("path")}>
          {t("remote.projectRemoteForm.projectFolderOnThatMachine")}
        </Label>
        <Input
          id={field("path")}
          value={path}
          onChange={(e) => setPath(e.target.value)}
          placeholder={t("remote.projectRemoteForm.homeMeCodeProject")}
          autoComplete="off"
          spellCheck={false}
        />
      </div>
      {error && (
        <p role="alert" className="text-xs text-destructive">
          {error}
        </p>
      )}
      {check && (
        <p role="status" className={check.reachable ? "text-xs" : "text-xs text-destructive"}>
          {check.reachable
            ? t("remote.projectRemoteForm.answers", {
                target: saved?.target ?? t("remote.projectRemoteForm.theMachine"),
              })
            : t("remote.projectRemoteForm.cannotReach", {
                error: check.error ?? t("remote.projectRemoteForm.noAnswer"),
              })}
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        <Button type="submit" size="sm" disabled={busy || !target.trim() || !path.trim()}>
          {t("common.save")}
        </Button>
        <Button type="button" size="sm" variant="outline" disabled={busy || !saved} onClick={test}>
          {t("remote.projectRemoteForm.testConnection")}
        </Button>
        <Button type="button" size="sm" variant="ghost" disabled={busy || !saved} onClick={clear}>
          {t("remote.projectRemoteForm.runHereInstead")}
        </Button>
      </div>
    </form>
  );
}

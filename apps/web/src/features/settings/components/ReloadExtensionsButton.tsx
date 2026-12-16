import { useState } from "react";
import { api } from "@/api/client";
import type { ReloadedExtensions } from "@/api/types";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n";

/** Reloads every MCP server and plugin without restarting Ingenious (PRD
 * §6.1 MCP tools, §6.2 Plugin architecture), for a change made outside
 * Settings, such as an edited plugin. */
export function ReloadExtensionsButton({
  onReloaded,
  onError,
}: {
  onReloaded: (reloaded: ReloadedExtensions) => void;
  onError: (message: string | null) => void;
}) {
  const [busy, setBusy] = useState(false);
  const reload = () => {
    setBusy(true);
    onError(null);
    api
      .reloadExtensions()
      .then(onReloaded, (err: Error) => onError(err.message))
      .finally(() => setBusy(false));
  };
  return (
    <Button variant="outline" className="self-start" disabled={busy} onClick={reload}>
      {busy
        ? t("settings.reloadExtensionsButton.reloading")
        : t("settings.reloadExtensionsButton.reloadServersAndPlugins")}
    </Button>
  );
}

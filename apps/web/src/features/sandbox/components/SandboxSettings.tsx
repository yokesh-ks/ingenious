import { useCallback, useRef, useState } from "react";
import { api } from "@/api/client";
import type { SandboxInfo } from "@/api/types";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { t } from "@/i18n";

interface SandboxSettingsProps {
  sandbox: SandboxInfo | null;
  sessionId: string;
  disabled?: boolean;
}

/**
 * Toggles for the session's sandbox: network access for commands, and Use
 * my browser, which is off by default and warns that the agent then acts
 * with the user's sign-ins (PRD §6.1 Browser).
 */
export default function SandboxSettings({
  sandbox,
  sessionId,
  disabled = false,
}: SandboxSettingsProps) {
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const networkEnabled = sandbox?.network ?? false;
  const useMyBrowser = sandbox?.use_my_browser ?? false;

  const savingRef = useRef(saving);
  savingRef.current = saving;

  const save = useCallback(
    async (network: boolean, myBrowser?: boolean) => {
      if (disabled || savingRef.current) return;
      setSaving(true);
      setError(null);
      try {
        await api.setSandboxPolicy(sessionId, network, myBrowser);
      } catch (err) {
        setError((err as Error).message);
      } finally {
        setSaving(false);
      }
    },
    [disabled, sessionId],
  );
  const handleToggle = useCallback((checked: boolean) => save(checked), [save]);
  const handleBrowserToggle = useCallback(
    (checked: boolean) => save(networkEnabled, checked),
    [save, networkEnabled],
  );

  if (!sandbox) {
    return (
      <div className="flex items-center gap-2 text-xs text-muted-foreground">
        <span>{t("sandbox.sandboxSettings.sandboxLoading")}</span>
      </div>
    );
  }

  return (
    <div className="flex flex-wrap items-center gap-2">
      <Label htmlFor="sandbox-network" className="text-xs font-medium">
        {t("sandbox.sandboxSettings.networkAccess")}
      </Label>
      <Switch
        id="sandbox-network"
        checked={networkEnabled}
        onCheckedChange={handleToggle}
        disabled={disabled || saving}
        aria-label={t("sandbox.sandboxSettings.enableNetworkAccessForThis")}
      />
      <Label htmlFor="sandbox-my-browser" className="text-xs font-medium">
        {t("sandbox.sandboxSettings.useMyBrowser")}
      </Label>
      <Switch
        id="sandbox-my-browser"
        checked={useMyBrowser}
        onCheckedChange={handleBrowserToggle}
        disabled={disabled || saving}
        aria-label={t("sandbox.sandboxSettings.letTheAgentWorkIn")}
        aria-describedby="sandbox-my-browser-warning"
      />
      <span id="sandbox-my-browser-warning" className="text-xs text-muted-foreground">
        {t("sandbox.sandboxSettings.theAgentWorksInTabs")}
      </span>
      {saving && <span className="text-xs text-muted-foreground">{t("common.saving")}</span>}
      {error && (
        <span className="text-xs text-destructive" role="alert">
          {error}
        </span>
      )}
      {!sandbox.active && (
        <span className="text-xs text-muted-foreground">
          {t("sandbox.sandboxSettings.sandboxInactive")}
        </span>
      )}
    </div>
  );
}

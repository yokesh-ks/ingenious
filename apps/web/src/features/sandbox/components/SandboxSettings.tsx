import { useCallback, useState } from "react";
import { api } from "@/api/client";
import type { SandboxInfo } from "@/api/types";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";

interface SandboxSettingsProps {
  sandbox: SandboxInfo | null;
  sessionId: string;
  onChange: (network: boolean) => void;
  disabled?: boolean;
}

/** A toggle for the session's network sandbox policy. */
export default function SandboxSettings({
  sandbox,
  sessionId,
  onChange,
  disabled = false,
}: SandboxSettingsProps) {
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const networkEnabled = sandbox?.network ?? false;

  const handleToggle = useCallback(
    async (checked: boolean) => {
      if (disabled || saving) return;
      setSaving(true);
      setError(null);
      try {
        await api.setSandboxPolicy(sessionId, checked);
        onChange(checked);
      } catch (err) {
        setError((err as Error).message);
      } finally {
        setSaving(false);
      }
    },
    [disabled, saving, sessionId, onChange],
  );

  if (!sandbox) {
    return (
      <div className="flex items-center gap-2 text-xs text-muted-foreground">
        <span>Sandbox: loading…</span>
      </div>
    );
  }

  return (
    <div className="flex items-center gap-2">
      <Label htmlFor="sandbox-network" className="text-xs font-medium">
        Network access
      </Label>
      <Switch
        id="sandbox-network"
        checked={networkEnabled}
        onCheckedChange={handleToggle}
        disabled={disabled || saving}
        aria-label="Enable network access for this session"
      />
      {saving && <span className="text-xs text-muted-foreground">Saving…</span>}
      {error && (
        <span className="text-xs text-destructive" role="alert">
          {error}
        </span>
      )}
      {!sandbox.active && <span className="text-xs text-muted-foreground">(Sandbox inactive)</span>}
    </div>
  );
}

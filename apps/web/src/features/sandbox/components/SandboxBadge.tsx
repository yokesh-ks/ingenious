import { ShieldAlertIcon, ShieldCheckIcon, ShieldOffIcon } from "lucide-react";
import type { SandboxInfo } from "@/api/types";

/** Warns when the session's commands are not sandboxed; a working sandbox shows its name, network state, Use my browser and writable folders. */
export default function SandboxBadge({ sandbox }: { sandbox: SandboxInfo | null }) {
  if (!sandbox) return null;
  if (sandbox.problem) {
    return (
      // biome-ignore lint/a11y/useSemanticElements: a fieldset would imply form controls
      <div
        role="group"
        aria-label="Sandbox"
        className="flex items-center gap-1.5 text-xs text-destructive"
      >
        <ShieldAlertIcon aria-hidden className="size-3.5" />
        <span>Sandbox unavailable: {sandbox.problem}</span>
      </div>
    );
  }
  if (!sandbox.active) {
    return (
      // biome-ignore lint/a11y/useSemanticElements: a fieldset would imply form controls
      <div
        role="group"
        aria-label="Sandbox"
        className="flex items-center gap-1.5 text-xs text-muted-foreground"
      >
        <ShieldOffIcon aria-hidden className="size-3.5" />
        <span>Commands are not sandboxed</span>
      </div>
    );
  }
  const folders = sandbox.writable.join(", ");
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset would imply form controls
    <div
      role="group"
      aria-label="Sandbox"
      className="flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground"
    >
      <ShieldCheckIcon aria-hidden className="size-3.5 shrink-0" />
      <span className="shrink-0">
        {sandbox.name} · network {sandbox.network ? "on" : "off"}
        {sandbox.use_my_browser ? " · your browser" : ""}
      </span>
      {folders ? (
        <span className="truncate" title={folders}>
          · writable: {folders}
        </span>
      ) : null}
    </div>
  );
}

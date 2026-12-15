import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { PluginList } from "@/api/types";
import { StateBadge } from "./McpServersSection";
import { ReloadExtensionsButton } from "./ReloadExtensionsButton";

/** The plugins found in the plugins folder (PRD §6.2 Plugin architecture):
 * each with the tools and model providers it adds, or why it did not load. */
export default function PluginsSection() {
  const [list, setList] = useState<PluginList | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [reloadError, setReloadError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api.plugins().then(
      (found) => !cancelled && setList(found),
      (err: Error) => !cancelled && setError(err.message),
    );
    return () => {
      cancelled = true;
    };
  }, []);

  if (error) return <p className="text-sm text-destructive">{error}</p>;
  if (!list) return <p className="text-sm text-muted-foreground">Loading plugins…</p>;

  return (
    <>
      <p className="text-sm text-muted-foreground">
        A plugin is a folder with a <code className="font-mono">plugin.json</code> in{" "}
        <code className="break-all font-mono">{list.folder}</code>. Its tools are offered to the
        agent beside the built-in ones, ask for approval like a command, and run inside the
        session's sandbox. Its model providers' models join the model picker. After changing a
        plugin, reload to use it from the agent's next request.
      </p>
      <ReloadExtensionsButton
        onReloaded={(reloaded) => setList(reloaded.plugins)}
        onError={setReloadError}
      />
      {reloadError && (
        <p role="alert" className="text-sm text-destructive">
          {reloadError}
        </p>
      )}
      {list.plugins.length === 0 ? (
        <p className="text-sm text-muted-foreground">No plugins yet.</p>
      ) : (
        <ul aria-label="Plugins" className="flex flex-col gap-2">
          {list.plugins.map((plugin) => (
            <li key={plugin.id} className="flex flex-col gap-2 rounded-lg border p-3">
              <div className="min-w-0">
                <p className="flex items-center gap-2 text-sm font-medium">
                  <span className="truncate">{plugin.name}</span>
                  <StateBadge state={plugin.state} ready="Loaded" />
                </p>
                {plugin.description && (
                  <p className="text-xs text-muted-foreground">{plugin.description}</p>
                )}
                <p className="truncate font-mono text-xs text-muted-foreground">{plugin.path}</p>
              </div>
              {plugin.error && (
                <p
                  className={`whitespace-pre-wrap text-xs ${
                    plugin.state === "failed" ? "text-destructive" : "text-muted-foreground"
                  }`}
                >
                  {plugin.state === "ready"
                    ? `The last reload failed, so the earlier version stays in use: ${plugin.error}`
                    : plugin.error}
                </p>
              )}
              {plugin.tools.length > 0 && (
                <ul aria-label={`Tools of ${plugin.name}`} className="flex flex-col gap-1">
                  {plugin.tools.map((tool) => (
                    <li key={tool.offered_as} className="text-xs">
                      <span className="font-mono">{tool.name}</span>
                      <span className="text-muted-foreground"> — {tool.description}</span>
                    </li>
                  ))}
                </ul>
              )}
              {plugin.providers.length > 0 && (
                <ul
                  aria-label={`Model providers of ${plugin.name}`}
                  className="flex flex-col gap-1"
                >
                  {plugin.providers.map((provider) => (
                    <li key={provider.id} className="text-xs">
                      <span className="font-medium">{provider.name}</span>
                      <span className="text-muted-foreground"> — {provider.models.join(", ")}</span>
                    </li>
                  ))}
                </ul>
              )}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

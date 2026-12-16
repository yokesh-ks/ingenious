import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { PluginList } from "@/api/types";
import { t } from "@/i18n";
import { tRich } from "@/i18n/rich";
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
  if (!list)
    return (
      <p className="text-sm text-muted-foreground">{t("settings.pluginsSection.loadingPlugins")}</p>
    );

  return (
    <>
      <p className="text-sm text-muted-foreground">
        {tRich(
          "settings.pluginsSection.intro",
          {
            code: (chunk) => <code className="font-mono">{chunk}</code>,
            folder: (chunk) => <code className="break-all font-mono">{chunk}</code>,
          },
          { folder: list.folder },
        )}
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
        <p className="text-sm text-muted-foreground">{t("settings.pluginsSection.noPluginsYet")}</p>
      ) : (
        <ul aria-label={t("settings.pluginsSection.plugins")} className="flex flex-col gap-2">
          {list.plugins.map((plugin) => (
            <li key={plugin.id} className="flex flex-col gap-2 rounded-lg border p-3">
              <div className="min-w-0">
                <p className="flex items-center gap-2 text-sm font-medium">
                  <span className="truncate">{plugin.name}</span>
                  <StateBadge state={plugin.state} ready={t("settings.pluginsSection.loaded")} />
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
                    ? t("settings.pluginsSection.lastReloadFailed", { error: plugin.error })
                    : plugin.error}
                </p>
              )}
              {plugin.tools.length > 0 && (
                <ul
                  aria-label={t("settings.pluginsSection.toolsOf", { name: plugin.name })}
                  className="flex flex-col gap-1"
                >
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
                  aria-label={t("settings.pluginsSection.modelProvidersOf", { name: plugin.name })}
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

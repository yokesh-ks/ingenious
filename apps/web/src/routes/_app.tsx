import { createFileRoute, Outlet } from "@tanstack/react-router";
import { HostGate } from "@/host";
import { t } from "@/i18n";

/** The signed-in app: the shell wraps every feature screen (#748). */
export const Route = createFileRoute("/_app")({
  component: () => (
    <HostGate>
      <div className="grid min-h-dvh grid-cols-[var(--rail-width)_1fr]">
        <nav aria-label={t("web.rail.label")} className="bg-rail" />
        <main className="min-w-0">
          <Outlet />
        </main>
      </div>
    </HostGate>
  ),
});

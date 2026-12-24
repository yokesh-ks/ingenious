import { createFileRoute, Outlet } from "@tanstack/react-router";

/** The signed-in app: the shell wraps every feature screen (#748). */
export const Route = createFileRoute("/_app")({
  component: () => (
    <div className="grid min-h-dvh grid-cols-[var(--rail-width)_1fr]">
      <nav aria-label="Features" className="bg-rail" />
      <main className="min-w-0">
        <Outlet />
      </main>
    </div>
  ),
});

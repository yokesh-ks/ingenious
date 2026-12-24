import { createFileRoute, Outlet } from "@tanstack/react-router";
import { HostGate } from "@/host";
import { Shell } from "@/shell";

/** The signed-in app: every feature screen sits in the shell. */
export const Route = createFileRoute("/_app")({
  component: () => (
    <HostGate>
      <Shell>
        <Outlet />
      </Shell>
    </HostGate>
  ),
});

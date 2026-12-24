import { createFileRoute, redirect } from "@tanstack/react-router";
import { DEFAULT_SETTINGS } from "@/features/settings/pages";

export const Route = createFileRoute("/_app/settings/")({
  beforeLoad: () => {
    throw redirect({
      to: "/settings/$section",
      params: { section: DEFAULT_SETTINGS },
      replace: true,
    });
  },
});

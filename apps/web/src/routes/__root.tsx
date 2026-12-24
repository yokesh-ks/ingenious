import { createRootRoute, Link, Outlet } from "@tanstack/react-router";
import { t } from "@/i18n";

export const Route = createRootRoute({
  component: () => <Outlet />,
  notFoundComponent: NotFound,
});

function NotFound() {
  return (
    <section className="flex flex-col items-start gap-3 p-8">
      <h1 className="text-[length:var(--text-lg)] font-medium">{t("web.notFound.title")}</h1>
      <p className="text-ink-muted">{t("web.notFound.body")}</p>
      <Link to="/" className="text-cobalt underline-offset-4 hover:underline">
        {t("web.notFound.home")}
      </Link>
    </section>
  );
}

import { createFileRoute, Link } from "@tanstack/react-router";
import { demos } from "@/gallery/demos";
import { t } from "@/i18n";

export const Route = createFileRoute("/gallery/")({
  component: () => (
    <main className="mx-auto flex max-w-3xl flex-col gap-4 p-8">
      <h1 className="text-[length:var(--text-lg)] font-medium">{t("web.page.gallery")}</h1>
      <ul className="grid grid-cols-2 gap-2 sm:grid-cols-3">
        {Object.entries(demos).map(([id, demo]) => (
          <li key={id}>
            <Link
              to="/gallery/$component"
              params={{ component: id }}
              className="block rounded-md border border-line bg-surface px-3 py-2 hover:bg-surface-sunken"
            >
              {demo.title}
            </Link>
          </li>
        ))}
      </ul>
    </main>
  ),
});

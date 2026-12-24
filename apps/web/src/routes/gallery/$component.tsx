import { createFileRoute, Link, notFound } from "@tanstack/react-router";
import { demos } from "@/gallery/demos";
import { t } from "@/i18n";

/** One component's demo, side by side in light and dark. */
export const Route = createFileRoute("/gallery/$component")({
  loader: ({ params }) => {
    if (!demos[params.component]) throw notFound();
  },
  component: function GalleryPage() {
    const { component } = Route.useParams();
    const demo = demos[component];
    if (!demo) return null;
    return (
      <main className="flex flex-col gap-4 p-8">
        <Link to="/gallery" className="text-sm text-cobalt hover:underline">
          {t("web.page.gallery")}
        </Link>
        <h1 className="text-[length:var(--text-lg)] font-medium">{demo.title}</h1>
        <div className="grid gap-4 lg:grid-cols-2">
          {(["light", "dark"] as const).map((theme) => (
            <section
              key={theme}
              data-theme={theme}
              aria-label={theme}
              className="rounded-lg border border-line bg-background p-6 text-foreground"
            >
              {demo.render()}
            </section>
          ))}
        </div>
      </main>
    );
  },
});

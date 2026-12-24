import { createRootRoute, Link, Outlet } from "@tanstack/react-router";

export const Route = createRootRoute({
  component: () => <Outlet />,
  notFoundComponent: NotFound,
});

function NotFound() {
  return (
    <section className="flex flex-col items-start gap-3 p-8">
      <h1 className="text-[length:var(--text-lg)] font-medium">This page does not exist</h1>
      <p className="text-ink-muted">The address may be old or mistyped.</p>
      <Link to="/" className="text-cobalt underline-offset-4 hover:underline">
        Go to Home
      </Link>
    </section>
  );
}

import { createFileRoute } from "@tanstack/react-router";
import { PairPage } from "@/features/onboarding/pair";

type PairSearch = { code?: string };

export const Route = createFileRoute("/pair")({
  validateSearch: (search: Record<string, unknown>): PairSearch =>
    typeof search.code === "string" && search.code.length > 0 ? { code: search.code } : {},
  component: function Pair() {
    const { code } = Route.useSearch();
    return <PairPage code={code} />;
  },
});

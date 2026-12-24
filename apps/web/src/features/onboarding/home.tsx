import { useState } from "react";
import { Checklist } from "./checklist";
import { OnboardingGuide } from "./guide";
import { useLocalModels, useProviders, useRepositories } from "./api";

const GUIDE_DISMISSED = "ingenious.onboarding-dismissed";
const CHECKLIST_DISMISSED = "ingenious.checklist-dismissed";

function remembered(key: string): boolean {
  try {
    return localStorage.getItem(key) === "1";
  } catch {
    return false;
  }
}
function remember(key: string) {
  try {
    localStorage.setItem(key, "1");
  } catch {
    // Storage can be off; the choice lasts for this visit.
  }
}

/** Home: the first-run guide until the first task can run, then the checklist. */
export function Home() {
  const providers = useProviders();
  const local = useLocalModels();
  const repositories = useRepositories();
  const [guideHidden, setGuideHidden] = useState(() => remembered(GUIDE_DISMISSED));
  const [checklistHidden, setChecklistHidden] = useState(() => remembered(CHECKLIST_DISMISSED));
  if (providers.isPending || repositories.isPending) return null;
  const ready =
    ((providers.data ?? []).some((p) => p.source) ||
      Boolean(local.data?.reachable && local.data.models.length)) &&
    (repositories.data?.length ?? 0) > 0;
  if (!ready && !guideHidden) {
    return (
      <OnboardingGuide
        onDismiss={() => {
          remember(GUIDE_DISMISSED);
          setGuideHidden(true);
        }}
      />
    );
  }
  return (
    <div className="mx-auto flex max-w-3xl flex-col gap-6 p-8">
      {!checklistHidden && (
        <Checklist
          onDismiss={() => {
            remember(CHECKLIST_DISMISSED);
            setChecklistHidden(true);
          }}
        />
      )}
    </div>
  );
}

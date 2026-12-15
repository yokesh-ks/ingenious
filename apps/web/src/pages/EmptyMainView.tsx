import { useState } from "react";
import OnboardingGuide from "@/features/onboarding/components/OnboardingGuide";
import { dismissGuide, isGuideDismissed } from "@/features/onboarding/guide-state";

function SelectProjectHint() {
  return (
    <main className="flex flex-1 items-center justify-center px-4 py-6">
      <p className="text-sm text-muted-foreground">
        Select a project or open a folder to get started.
      </p>
    </main>
  );
}

/**
 * Shown at `/` once the projects list lives in the sidebar. On a first run it
 * holds the guide to the first task until the user dismisses it or starts
 * that task (PRD §6.2 Onboarding).
 */
export default function EmptyMainView() {
  const [guideAway, setGuideAway] = useState(isGuideDismissed);
  if (guideAway) return <SelectProjectHint />;

  const putAway = () => {
    dismissGuide();
    setGuideAway(true);
  };
  return <OnboardingGuide onDismiss={putAway} onStarted={putAway} ready={<SelectProjectHint />} />;
}

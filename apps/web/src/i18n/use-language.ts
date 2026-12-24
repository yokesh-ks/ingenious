import { useSyncExternalStore } from "react";
import { getLanguage, setLanguage, subscribeLanguage } from ".";

/** The language in use; components re-render when it changes. */
export function useLanguage() {
  const language = useSyncExternalStore(subscribeLanguage, getLanguage);
  return { language, setLanguage };
}

// Puts the catalogue's English extension strings in place for t(), as the
// pages do at start, so tests read the words a person sees. Import it
// first in a test file whose code shows text.

import { readFileSync } from "node:fs";
import { useStrings } from "../src/lib/i18n.js";

// .build/test/ → the repository root
export const ENGLISH: Record<string, string> = Object.fromEntries(
  Object.entries(JSON.parse(readFileSync(new URL("../../../../locales/en.json", import.meta.url), "utf8")) as Record<string, string>).filter(
    ([key]) => key.startsWith("extension."),
  ),
);

useStrings(ENGLISH);

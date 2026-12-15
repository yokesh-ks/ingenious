import { createContext, useContext } from "react";
import type { OpenPreview } from "@/features/workspace-panel/hooks/use-opened-previews";

/** Opens the Preview tab in the workspace panel; absent where there is no
 * panel. */
export const OpenPreviewContext = createContext<OpenPreview | null>(null);

export const useOpenPreview = () => useContext(OpenPreviewContext);

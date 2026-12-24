import { createContext, type ReactNode, useContext, useState } from "react";
import { desktopPlatform } from "./desktop";
import type { Platform } from "./platform";
import { webPlatform } from "./web";

const PlatformContext = createContext<Platform>(webPlatform);

/** The one place that picks this machine's answers. */
export function PlatformProvider({
  platform,
  children,
}: {
  platform?: Platform;
  children: ReactNode;
}) {
  const [chosen] = useState(() => platform ?? desktopPlatform() ?? webPlatform);
  return <PlatformContext.Provider value={chosen}>{children}</PlatformContext.Provider>;
}

export function usePlatform(): Platform {
  return useContext(PlatformContext);
}

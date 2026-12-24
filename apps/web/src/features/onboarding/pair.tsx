import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { storeToken, useHost, useHostSwitch } from "@/host";
import { type MessageKey, t } from "@/i18n";
import type { DeviceInfo, DeviceList, RemoteCapability } from "@/protocol";
import { useClaimPairing } from "./api";

const CAPABILITY: Record<RemoteCapability, MessageKey> = {
  chat: "settings.remote.capability.chat",
  workbench_view: "settings.remote.capability.workbenchView",
  workbench_control: "settings.remote.capability.workbenchControl",
  terminal: "settings.remote.capability.terminal",
  file_operations: "settings.remote.capability.fileOperations",
  bot_approvals: "settings.remote.capability.botApprovals",
  usage: "settings.remote.capability.usage",
};

/** What the new pairing may do, read with its own token. */
function useOwnAccess(paired: { device_id: string; token: string } | undefined) {
  const host = useHost();
  return useQuery({
    queryKey: ["pairing", "access", paired?.device_id],
    enabled: Boolean(paired),
    queryFn: async (): Promise<DeviceInfo | null> => {
      if (!paired) return null;
      const own = host.withToken(paired.token);
      const list = await own.get<DeviceList>("/api/devices");
      return list.devices.find((d) => d.id === paired.device_id) ?? null;
    },
    retry: false,
  });
}

/** /pair?code=…: claims the code, keeps the token and shows what this browser may do. */
export function PairPage({ code }: { code?: string }) {
  const claim = useClaimPairing();
  const { base } = useHostSwitch();
  const started = useRef(false);
  useEffect(() => {
    if (!code || started.current) return;
    started.current = true;
    claim.mutate(code, { onSuccess: (paired) => storeToken(paired.token, base) });
  }, [code, claim, base]);
  const access = useOwnAccess(claim.data);
  return (
    <main className="grid min-h-dvh place-items-center p-8">
      <section className="flex max-w-md flex-col gap-3">
        <h1 className="text-[length:var(--text-lg)] font-medium">{t("pairing.page.title")}</h1>
        {!code && (
          <p role="alert" className="text-sm text-fault">
            {t("pairing.page.noCode")}
          </p>
        )}
        {code && claim.isPending && (
          <p role="status" className="text-sm text-ink-muted">
            {t("pairing.page.pairing")}
          </p>
        )}
        {claim.isError && (
          <>
            <p role="alert" className="text-sm text-fault">
              {claim.error.message}
            </p>
            <p className="text-sm text-ink-muted">{t("pairing.page.tryAgain")}</p>
          </>
        )}
        {claim.isSuccess && (
          <>
            <h2 className="mt-2 font-medium">{t("web.pairing.access.title")}</h2>
            {access.data && access.data.capabilities.length > 0 ? (
              <>
                <ul className="flex flex-wrap gap-1.5" aria-label={t("web.pairing.access.title")}>
                  {access.data.capabilities.map((c) => (
                    <li key={c}>
                      <Badge variant="outline">{t(CAPABILITY[c])}</Badge>
                    </li>
                  ))}
                </ul>
                {access.data.policy === "ask_for_changes" && (
                  <p className="text-sm text-ink-muted">{t("web.pairing.access.approval")}</p>
                )}
              </>
            ) : (
              !access.isPending && (
                <p className="text-sm text-ink-muted">{t("web.pairing.access.none")}</p>
              )
            )}
            <Button className="w-fit" onClick={() => window.location.replace("/")}>
              {t("web.pairing.open")}
            </Button>
          </>
        )}
      </section>
    </main>
  );
}

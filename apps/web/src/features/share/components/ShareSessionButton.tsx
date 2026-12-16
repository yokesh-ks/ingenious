import { CheckIcon, CopyIcon, Share2Icon } from "lucide-react";
import { toast } from "sonner";
import { useCopy } from "@/components/markdown/code-tools";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Popover,
  PopoverContent,
  PopoverDescription,
  PopoverHeader,
  PopoverTitle,
  PopoverTrigger,
} from "@/components/ui/popover";
import { t } from "@/i18n";
import { shareUrl } from "../api/share-api";
import { useSessionShare } from "../hooks/use-session-share";

/**
 * Shares a session as a read-only live link a teammate can open to watch
 * the agent work, and revokes it (PRD §6.2 Session sharing).
 */
export default function ShareSessionButton({ sessionId }: { sessionId: string }) {
  const { share, busy, create, revoke } = useSessionShare(sessionId);
  const url = share ? shareUrl(window.location.origin, share.token) : "";
  const { copied, copy } = useCopy(url);

  function makeLink() {
    create().catch((err: Error) =>
      toast.error(t("share.shareSessionButton.couldNotShare", { error: err.message })),
    );
  }

  function revokeLink() {
    revoke().then(
      () => toast.success(t("share.shareSessionButton.linkRevoked")),
      (err: Error) =>
        toast.error(t("share.shareSessionButton.couldNotRevoke", { error: err.message })),
    );
  }

  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button type="button" variant="ghost" size="sm">
          <Share2Icon aria-hidden className="size-3.5" />
          {share ? t("share.shareSessionButton.shared") : t("share.shareSessionButton.share")}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="w-80">
        <PopoverHeader>
          <PopoverTitle>{t("share.shareSessionButton.shareThisSession")}</PopoverTitle>
          <PopoverDescription>
            {t("share.shareSessionButton.anyoneWithTheLinkCan")}
          </PopoverDescription>
        </PopoverHeader>
        {share ? (
          <>
            <div className="flex items-center gap-2">
              <Input
                readOnly
                value={url}
                aria-label={t("share.shareSessionButton.shareLink")}
                onFocus={(e) => e.target.select()}
              />
              <Button
                type="button"
                variant="outline"
                size="icon-sm"
                aria-label={copied ? t("common.copied") : t("share.shareSessionButton.copyLink")}
                onClick={copy}
              >
                {copied ? <CheckIcon className="size-4" /> : <CopyIcon className="size-4" />}
              </Button>
            </div>
            <Button
              type="button"
              variant="destructive"
              size="sm"
              disabled={busy}
              onClick={revokeLink}
            >
              {t("share.shareSessionButton.revokeLink")}
            </Button>
          </>
        ) : (
          <Button type="button" size="sm" disabled={busy} onClick={makeLink}>
            {t("share.shareSessionButton.createLink")}
          </Button>
        )}
      </PopoverContent>
    </Popover>
  );
}

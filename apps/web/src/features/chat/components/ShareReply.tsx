import { CheckIcon, Share2Icon } from "lucide-react";
import { useEffect, useState } from "react";
import { t } from "@/i18n";
import { type ShareSource, shareText } from "../model/share";

/**
 * Shares a reply: the browser's share sheet when it has one, otherwise a
 * copy of the same text to the clipboard.
 */
export default function ShareReply({ text, source }: { text: string; source: ShareSource }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 1500);
    return () => clearTimeout(timer);
  }, [copied]);

  const share = async () => {
    const body = shareText(text, source);
    if (typeof navigator.share === "function") {
      try {
        await navigator.share({ title: `${source.project} · ${source.session}`, text: body });
      } catch {
        // The user closed the share sheet.
      }
      return;
    }
    if (!navigator.clipboard) return;
    try {
      await navigator.clipboard.writeText(body);
      setCopied(true);
    } catch {
      // The clipboard refused the write (permissions).
    }
  };

  return (
    <button
      type="button"
      aria-label={copied ? t("chat.shareReply.copiedToShare") : t("chat.shareReply.shareReply")}
      onClick={() => void share()}
      className="inline-flex size-6 items-center justify-center rounded-lg text-xs text-muted-foreground hover:bg-muted hover:text-foreground"
    >
      {copied ? <CheckIcon className="size-3.5" /> : <Share2Icon className="size-3.5" />}
    </button>
  );
}

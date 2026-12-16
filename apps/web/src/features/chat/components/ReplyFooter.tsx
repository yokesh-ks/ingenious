import { CheckIcon, CopyIcon, ThumbsDownIcon, ThumbsUpIcon } from "lucide-react";
import type { ReplyRating, Usage } from "@/api/types";
import { useCopy } from "@/components/markdown/code-tools";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import { t } from "@/i18n";
import { formatClock, formatTokens, totalTokens } from "../model/format";
import type { ShareSource } from "../model/share";
import ShareReply from "./ShareReply";
import UsageBreakdown from "./UsageBreakdown";

/**
 * The line under a turn's last reply: Copy, Share, the tokens the turn used (with
 * each bucket on hover) and when it finished.
 */
export default function ReplyFooter({
  text,
  usage,
  at,
  share,
  rating = null,
  onRate,
}: {
  text: string;
  usage: Usage | null;
  at: number | null;
  share?: ShareSource;
  /** The reply's rating, if the user gave one. */
  rating?: ReplyRating | null;
  /** Rates the reply; `null` clears it. Without it no rating shows. */
  onRate?: (rating: ReplyRating | null) => void;
}) {
  const { copied, copy } = useCopy(text);
  return (
    <TooltipProvider>
      <div className="flex items-center gap-3 text-xs text-muted-foreground">
        <button
          type="button"
          aria-label={copied ? t("common.copied") : t("chat.replyFooter.copyReply")}
          onClick={copy}
          className="inline-flex size-6 items-center justify-center rounded-lg hover:bg-muted hover:text-foreground"
        >
          {copied ? <CheckIcon className="size-3.5" /> : <CopyIcon className="size-3.5" />}
        </button>
        {share && <ShareReply text={text} source={share} />}
        {onRate && (
          <>
            <RateButton kind="up" rating={rating} onRate={onRate} />
            <RateButton kind="down" rating={rating} onRate={onRate} />
          </>
        )}
        {usage && (
          <Tooltip>
            <TooltipTrigger asChild>
              <button type="button" className="tabular-nums hover:text-foreground">
                {t("chat.replyFooter.usageTok", { value: formatTokens(totalTokens(usage)) })}
              </button>
            </TooltipTrigger>
            <TooltipContent>
              <UsageBreakdown usage={usage} />
            </TooltipContent>
          </Tooltip>
        )}
        {at !== null && <span className="tabular-nums">{formatClock(at)}</span>}
      </div>
    </TooltipProvider>
  );
}

/** A thumb: pressing it rates the reply, pressing it again clears it. */
function RateButton({
  kind,
  rating,
  onRate,
}: {
  kind: ReplyRating;
  rating: ReplyRating | null;
  onRate: (rating: ReplyRating | null) => void;
}) {
  const pressed = rating === kind;
  const Icon = kind === "up" ? ThumbsUpIcon : ThumbsDownIcon;
  return (
    <button
      type="button"
      aria-label={kind === "up" ? t("chat.replyFooter.goodReply") : t("chat.replyFooter.badReply")}
      aria-pressed={pressed}
      onClick={() => onRate(pressed ? null : kind)}
      className={`inline-flex size-6 items-center justify-center rounded-lg hover:bg-muted hover:text-foreground ${
        pressed ? "bg-muted text-foreground" : ""
      }`}
    >
      <Icon className="size-3.5" fill={pressed ? "currentColor" : "none"} />
    </button>
  );
}

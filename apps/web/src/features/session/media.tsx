import { useQuery } from "@tanstack/react-query";
import { Images } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Sheet, SheetContent, SheetHeader, SheetTitle, SheetTrigger } from "@/components/ui/sheet";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { useHost } from "@/host";
import { t } from "@/i18n";
import type { MediaKind, MediaResults } from "@/protocol";

/** A chat's media gallery: pictures or videos from the user's own search instance, each opening its page. */
export function MediaButton({ sessionId }: { sessionId: string }) {
  const host = useHost();
  const [draft, setDraft] = useState("");
  const [search, setSearch] = useState<{ query: string; kind: MediaKind } | null>(null);
  const [kind, setKind] = useState<MediaKind>("images");
  const results = useQuery({
    queryKey: ["media", sessionId, search?.query, search?.kind],
    queryFn: () =>
      host.get<MediaResults>(
        `/api/sessions/${encodeURIComponent(sessionId)}/media?q=${encodeURIComponent(search?.query ?? "")}&kind=${search?.kind}&page=1`,
      ),
    enabled: search !== null,
  });
  return (
    <Sheet>
      <SheetTrigger asChild>
        <Button
          variant="ghost"
          size="sm"
          className="h-7 gap-1.5"
          aria-label={t("session.media.open")}
        >
          <Images aria-hidden className="size-3.5" />
        </Button>
      </SheetTrigger>
      <SheetContent className="flex w-[min(32rem,100vw)] flex-col gap-3 sm:max-w-none">
        <SheetHeader>
          <SheetTitle>{t("session.media.open")}</SheetTitle>
        </SheetHeader>
        <form
          className="flex flex-col gap-2 px-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (draft.trim()) setSearch({ query: draft.trim(), kind });
          }}
        >
          <div className="flex gap-2">
            <Input
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              aria-label={t("session.media.query")}
              placeholder={t("session.media.query")}
            />
            <Button type="submit" disabled={!draft.trim()}>
              {t("session.media.search")}
            </Button>
          </div>
          <ToggleGroup
            type="single"
            size="sm"
            value={kind}
            onValueChange={(v) => v && setKind(v as MediaKind)}
            aria-label={t("session.media.kind")}
            className="self-start"
          >
            <ToggleGroupItem value="images">{t("session.media.images")}</ToggleGroupItem>
            <ToggleGroupItem value="videos">{t("session.media.videos")}</ToggleGroupItem>
          </ToggleGroup>
        </form>
        <div className="min-h-0 flex-1 overflow-y-auto px-4 pb-4">
          {results.error && (
            <p role="alert" className="text-sm text-fault">
              {results.error.message}
            </p>
          )}
          {results.data?.hits.length === 0 && (
            <p className="text-sm text-ink-muted">{t("session.media.none")}</p>
          )}
          <ul className="grid grid-cols-2 gap-2 sm:grid-cols-3">
            {results.data?.hits.map((hit) => (
              <li key={hit.url}>
                <a
                  href={hit.url}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="block overflow-hidden rounded-md border border-line hover:border-line-strong"
                >
                  {(hit.thumbnail ?? hit.image) && (
                    <img
                      src={hit.thumbnail ?? hit.image}
                      alt={hit.title}
                      loading="lazy"
                      className="aspect-video w-full object-cover"
                    />
                  )}
                  <span className="block truncate px-1.5 py-1 text-xs">{hit.title}</span>
                </a>
              </li>
            ))}
          </ul>
        </div>
      </SheetContent>
    </Sheet>
  );
}

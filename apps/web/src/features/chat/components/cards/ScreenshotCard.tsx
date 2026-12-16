import type { JsonValue } from "@/api/types";
import { Dialog, DialogContent, DialogTitle, DialogTrigger } from "@/components/ui/dialog";
import { CARD } from "./card-shell";

/** The image a `browser_screenshot` result carries, as an image address. */
export function screenshotSrc(meta: JsonValue | null): string | null {
  if (!meta || typeof meta !== "object" || Array.isArray(meta)) return null;
  const shot = meta.screenshot;
  if (!shot || typeof shot !== "object" || Array.isArray(shot)) return null;
  const { media_type: type, data } = shot;
  if (typeof type !== "string" || typeof data !== "string" || !type.startsWith("image/")) {
    return null;
  }
  return `data:${type};base64,${data}`;
}

/**
 * A screenshot the agent took of its browser's page (PRD §6.1 Browser):
 * a preview in the tool row that opens full size when clicked.
 */
export default function ScreenshotCard({ src }: { src: string }) {
  return (
    <Dialog>
      <DialogTrigger asChild>
        <button
          type="button"
          aria-label="Open the screenshot full size"
          className={`${CARD} block w-fit max-w-full cursor-zoom-in p-1`}
        >
          <img
            src={src}
            alt="Screenshot of the agent's browser page"
            className="max-h-56 max-w-full rounded-xl object-contain"
          />
        </button>
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] w-auto max-w-[90vw] overflow-auto p-2 sm:max-w-[90vw]">
        <DialogTitle className="sr-only">Screenshot of the agent's browser page</DialogTitle>
        <img
          src={src}
          alt="Screenshot of the agent's browser page, full size"
          className="max-w-none"
        />
      </DialogContent>
    </Dialog>
  );
}

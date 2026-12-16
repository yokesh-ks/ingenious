import { ImageIcon, XIcon } from "lucide-react";
import type { ImageInfo } from "@/api/types";
import type { PendingImage } from "@/features/session/images";
import { t } from "@/i18n";

/** The images attached in the composer, each a chip with its thumbnail and
 * a button that removes it (PRD §6.1 Image input). */
export function PendingImageChips({
  images,
  onRemove,
}: {
  images: PendingImage[];
  onRemove: (id: string) => void;
}) {
  return (
    <ul aria-label={t("session.imageChips.attachedImages")} className="flex flex-wrap gap-2">
      {images.map((image) => (
        <li
          key={image.id}
          className="flex max-w-48 items-center gap-1.5 rounded-md border bg-muted/50 py-1 pr-1 pl-1 text-xs text-foreground"
        >
          <img
            src={image.url}
            alt={image.attachment.name}
            className="size-8 shrink-0 rounded-sm object-cover"
          />
          <span className="min-w-0 truncate">{image.attachment.name}</span>
          <button
            type="button"
            aria-label={t("session.imageChips.remove", { name: image.attachment.name })}
            onClick={() => onRemove(image.id)}
            className="inline-flex size-5 shrink-0 items-center justify-center rounded-sm text-muted-foreground hover:bg-muted hover:text-foreground"
          >
            <XIcon className="size-3.5" />
          </button>
        </li>
      ))}
    </ul>
  );
}

/** The images a sent message carried, by name. */
export function SentImageChips({ images }: { images: ImageInfo[] }) {
  return (
    <ul
      aria-label={t("session.imageChips.imagesSent")}
      className="flex flex-wrap justify-end gap-1.5"
    >
      {images.map((image, index) => (
        <li
          // Two images may share a name.
          // biome-ignore lint/suspicious/noArrayIndexKey: the list never reorders
          key={index}
          className="flex max-w-48 items-center gap-1 rounded-md border px-1.5 py-0.5 text-xs text-muted-foreground"
        >
          <ImageIcon className="size-3.5 shrink-0" />
          <span className="min-w-0 truncate">{image.name}</span>
        </li>
      ))}
    </ul>
  );
}

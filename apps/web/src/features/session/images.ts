import type { ImageAttachment, ModelCatalog, SessionModel } from "@/api/types";
import { t } from "@/i18n";

/** The image formats every provider reads (PRD §6.1 Image input); the
 * server checks the same list. */
export const IMAGE_MEDIA_TYPES = ["image/png", "image/jpeg", "image/gif", "image/webp"];

/** The largest image sent, in bytes, as the server allows. */
export const MAX_IMAGE_BYTES = 5 * 1024 * 1024;

/** The most images one message carries, as the server allows. */
export const MAX_IMAGES = 10;

/** An image attached in the composer and not sent yet. */
export interface PendingImage {
  id: string;
  attachment: ImageAttachment;
  /** A `data:` URL for its thumbnail. */
  url: string;
}

function megabytes(bytes: number): string {
  return t("common.megabytes", { size: (bytes / (1024 * 1024)).toFixed(1) });
}

/** Why `file` cannot be sent to a model, or null when it can. */
export function imageProblem(file: Pick<File, "name" | "type" | "size">): string | null {
  if (!IMAGE_MEDIA_TYPES.includes(file.type)) {
    return t("session.images.wrongType", { name: file.name });
  }
  if (file.size === 0) return t("session.images.empty", { name: file.name });
  if (file.size > MAX_IMAGE_BYTES) {
    return t("session.images.tooLarge", {
      name: file.name,
      size: megabytes(file.size),
      max: megabytes(MAX_IMAGE_BYTES),
    });
  }
  return null;
}

/** Why the session's model cannot be sent images, or null when it can or
 * its support is unknown. */
export function imagesUnsupported(
  model: SessionModel | null,
  catalog: ModelCatalog | null,
): string | null {
  if (!model || !catalog) return null;
  const provider = catalog.providers.find((p) => p.id === model.provider);
  const found = provider?.models.find((m) => m.id === model.model);
  if (found?.details.images?.value !== false) return null;
  return t("session.images.modelCannotRead", { model: found.name });
}

let nextId = 0;

/** Reads `file` into an attachment and its thumbnail URL. */
export function readImage(file: File): Promise<PendingImage> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error(t("session.images.unreadable", { name: file.name })));
    reader.onload = () => {
      const url = String(reader.result);
      const comma = url.indexOf(",");
      nextId += 1;
      resolve({
        id: `image-${nextId}`,
        url,
        attachment: {
          name: file.name || "pasted-image",
          media_type: file.type,
          data: comma === -1 ? "" : url.slice(comma + 1),
        },
      });
    };
    reader.readAsDataURL(file);
  });
}

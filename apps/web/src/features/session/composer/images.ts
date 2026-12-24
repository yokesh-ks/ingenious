import { number, t } from "@/i18n";
import type { ImageAttachment, ModelCatalog, SessionModel } from "@/protocol";

/** The image formats every provider reads; the host checks the same list. */
export const IMAGE_MEDIA_TYPES = ["image/png", "image/jpeg", "image/gif", "image/webp"];
/** The largest image sent, in bytes, as the host allows. */
export const MAX_IMAGE_BYTES = 5 * 1024 * 1024;
/** The most images one message carries, as the host allows. */
export const MAX_IMAGES = 10;

/** An image attached in the composer and not sent yet. */
export type PendingImage = { id: string; attachment: ImageAttachment; url: string };

const megabytes = (bytes: number) =>
  t("web.composer.megabytes", { size: number(bytes / (1024 * 1024), 1) });

/** Why `file` cannot be sent to a model, or null when it can. */
export function imageProblem(file: Pick<File, "name" | "type" | "size">): string | null {
  if (!IMAGE_MEDIA_TYPES.includes(file.type))
    return t("web.composer.image.wrongType", { name: file.name });
  if (file.size === 0) return t("web.composer.image.empty", { name: file.name });
  if (file.size > MAX_IMAGE_BYTES) {
    return t("web.composer.image.tooLarge", {
      name: file.name,
      size: megabytes(file.size),
      max: megabytes(MAX_IMAGE_BYTES),
    });
  }
  return null;
}

/** Why the session's model cannot read images, or null when it can or nobody knows. */
export function imagesUnsupported(
  model: SessionModel | null,
  catalog: ModelCatalog | undefined,
): string | null {
  if (!model || !catalog) return null;
  const found = catalog.providers
    .find((p) => p.id === model.provider)
    ?.models.find((m) => m.id === model.model);
  if (found?.details.images?.value !== false) return null;
  return t("web.composer.image.modelCannotRead", { model: found.name });
}

let nextId = 0;

/** Reads `file` into an attachment and its thumbnail address. */
export function readImage(file: File): Promise<PendingImage> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.addEventListener("error", () =>
      reject(new Error(t("web.composer.image.unreadable", { name: file.name }))),
    );
    reader.addEventListener("load", () => {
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
    });
    reader.readAsDataURL(file);
  });
}

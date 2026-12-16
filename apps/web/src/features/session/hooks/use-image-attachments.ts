import { useCallback, useState } from "react";
import { imageProblem, MAX_IMAGES, type PendingImage, readImage } from "@/features/session/images";
import { t } from "@/i18n";

/**
 * The images attached in the composer before a message is sent (PRD §6.1
 * Image input). A file that cannot be sent is left out, and `onProblem`
 * says why, so nothing fails silently once the message goes.
 */
export function useImageAttachments(
  unsupported: string | null,
  onProblem: (message: string) => void,
) {
  const [images, setImages] = useState<PendingImage[]>([]);

  const add = useCallback(
    (files: File[]) => {
      if (files.length === 0) return;
      if (unsupported) {
        onProblem(unsupported);
        return;
      }
      const problems = files.map(imageProblem);
      let accepted = files.filter((_, index) => problems[index] === null);
      const room = Math.max(0, MAX_IMAGES - images.length);
      let problem = problems.find((p) => p !== null) ?? null;
      if (accepted.length > room) {
        accepted = accepted.slice(0, room);
        problem = t("session.images.tooMany", { max: MAX_IMAGES });
      }
      if (problem) onProblem(problem);
      if (accepted.length === 0) return;
      Promise.all(accepted.map(readImage))
        .then((read) => setImages((current) => [...current, ...read].slice(0, MAX_IMAGES)))
        .catch((err: Error) => onProblem(err.message));
    },
    [unsupported, onProblem, images.length],
  );

  const remove = useCallback((id: string) => {
    setImages((current) => current.filter((image) => image.id !== id));
  }, []);

  const clear = useCallback(() => setImages([]), []);

  return { images, add, remove, clear };
}

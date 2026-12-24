import { z } from "zod";
import { t } from "@/i18n";

/**
 * Schema pieces whose messages come from the catalogue. Build them inside a
 * component or hook, so the messages follow the language in use.
 */
export const rules = {
  required: () => z.string().trim().min(1, t("web.form.required")),
  url: () => z.url(t("web.form.url")),
  email: () => z.email(t("web.form.email")),
  number: (min?: number, max?: number) => {
    let n = z.number(t("web.form.number"));
    if (min !== undefined) n = n.min(min, t("web.form.min", { min }));
    if (max !== undefined) n = n.max(max, t("web.form.max", { max }));
    return n;
  },
};

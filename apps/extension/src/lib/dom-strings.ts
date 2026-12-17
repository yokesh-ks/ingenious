// Fills a page's words from the catalogue (#654): an element with
// data-i18n="key" gets the key's text, and data-i18n-placeholder,
// data-i18n-aria-label, data-i18n-alt and data-i18n-title set those
// attributes. The page's lang follows the language shown.

import { currentLanguage, t } from "./i18n.js";

export const TRANSLATED_ATTRIBUTES = ["placeholder", "aria-label", "alt", "title"] as const;

export function applyStrings(root: Document): void {
  root.documentElement.lang = currentLanguage();
  for (const element of root.querySelectorAll<HTMLElement>("[data-i18n]")) {
    element.textContent = t(element.dataset.i18n ?? "");
  }
  for (const attribute of TRANSLATED_ATTRIBUTES) {
    for (const element of root.querySelectorAll<HTMLElement>(`[data-i18n-${attribute}]`)) {
      element.setAttribute(attribute, t(element.getAttribute(`data-i18n-${attribute}`) ?? ""));
    }
  }
}

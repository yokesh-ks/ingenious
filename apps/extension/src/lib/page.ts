// The current page as context for a message (#581). The page is read only
// when the user asks, by the Attach this page box.

export interface PageContext {
  title: string;
  url: string;
  text: string;
}

/** The most page text a message carries. */
export const MAX_PAGE_TEXT = 20_000;

/** Runs in the page, so it must use nothing from outside itself. */
export function readPage(): PageContext {
  return {
    title: document.title,
    url: location.href,
    text: document.body ? document.body.innerText : "",
  };
}

export function withPage(message: string, page: PageContext | undefined): string {
  if (!page) return message;
  const text = page.text.trim().replace(/\n{3,}/g, "\n\n");
  const cut = text.length > MAX_PAGE_TEXT ? `${text.slice(0, MAX_PAGE_TEXT)}\n[…the rest of the page was left out]` : text;
  return `${message}\n\n---\nPage: ${page.title || page.url}\n${page.url}\n\n${cut}`;
}

/** Only ordinary web pages can be read; Chrome's own pages can't. */
export function readable(url: string | undefined): boolean {
  return url === undefined || /^https?:/i.test(url) || url.startsWith("file:");
}

/** A message as the panel shows it: what the user typed, and the page it carried. */
export function splitPage(message: string): { text: string; page?: string } {
  const at = message.indexOf("\n\n---\nPage: ");
  if (at < 0) return { text: message };
  const page = message.slice(at + "\n\n---\nPage: ".length).split("\n", 1)[0];
  return { text: message.slice(0, at), page };
}

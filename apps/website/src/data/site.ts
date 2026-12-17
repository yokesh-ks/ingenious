// Facts the pages share, kept in one place so a change lands everywhere.

export const repository = "https://github.com/yokesh-ks/ingenious";

// The command that starts Ingenious (PRD 2.0 §2: `npx ingenious` starts
// the host and opens it).
export const installCommand = "npx ingenious";

export const licence = { name: "Apache 2.0", url: `${repository}/blob/main/LICENSE` };

// A path inside the site, under the base path the site is served from
// (GitHub Pages serves it under the repository's name).
export function withBase(path: string): string {
  const base = import.meta.env.BASE_URL.replace(/\/?$/, "/");
  return `${base}${path.replace(/^\//, "")}`;
}

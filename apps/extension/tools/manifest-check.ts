// Checks the manifest that `npm run build` writes to dist/ (ADR 0031): a
// Manifest V3 extension whose files are all present, which asks only for
// permissions on the allow-list, and whose pages load only their own
// scripts and styles. A new permission is added here, in review.

/**
 * activeTab and scripting read the current page only when the user asks
 * (Attach this page, or a right-click capture from contextMenus); there is
 * no passive capture (PRD §16).
 */
export const ALLOWED_PERMISSIONS: readonly string[] = ["sidePanel", "storage", "activeTab", "scripting", "contextMenus"];
/** The host on this computer, on any port (docs/pairing.md). */
export const ALLOWED_HOST_PERMISSIONS: readonly string[] = ["http://127.0.0.1/*", "http://localhost/*"];
/** A host on another computer, asked for one origin at a time when pairing. */
export const ALLOWED_OPTIONAL_HOST_PERMISSIONS: readonly string[] = ["http://*/*", "https://*/*"];

export interface Files {
  exists(path: string): boolean;
  read(path: string): string | undefined;
}

type Json = { [key: string]: unknown };

function isObject(value: unknown): value is Json {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function strings(value: unknown): string[] | undefined {
  if (value === undefined) return [];
  if (!Array.isArray(value) || value.some((item) => typeof item !== "string")) return undefined;
  return value as string[];
}

// Paths a page loads with <script src> or <link href>.
export function pageReferences(html: string): string[] {
  const found: string[] = [];
  const pattern = /<(?:script|link)\b[^>]*?\b(?:src|href)\s*=\s*["']([^"']+)["']/gi;
  for (const match of html.matchAll(pattern)) found.push(match[1]!);
  return found;
}

function dirname(path: string): string {
  const slash = path.lastIndexOf("/");
  return slash < 0 ? "" : path.slice(0, slash + 1);
}

export function checkManifest(manifest: unknown, files: Files): string[] {
  const problems: string[] = [];
  if (!isObject(manifest)) return ["manifest.json is not a JSON object"];

  if (manifest.manifest_version !== 3) problems.push("manifest_version must be 3");
  for (const key of ["name", "version"]) {
    if (typeof manifest[key] !== "string" || manifest[key] === "") problems.push(`${key} is missing`);
  }
  if (typeof manifest.version === "string" && !/^\d+(\.\d+){0,3}$/.test(manifest.version)) {
    problems.push(`version "${manifest.version}" is not one to four dot-separated numbers`);
  }

  const pages: string[] = [];
  const background = manifest.background;
  if (!isObject(background) || typeof background.service_worker !== "string") {
    problems.push("background.service_worker is missing");
  } else {
    if (!files.exists(background.service_worker)) {
      problems.push(`background.service_worker ${background.service_worker} is not in the build`);
    }
    if (background.type !== "module") problems.push('background.type must be "module"');
  }

  const panel = manifest.side_panel;
  if (!isObject(panel) || typeof panel.default_path !== "string") {
    problems.push("side_panel.default_path is missing");
  } else if (!files.exists(panel.default_path)) {
    problems.push(`side_panel.default_path ${panel.default_path} is not in the build`);
  } else {
    pages.push(panel.default_path);
  }

  const permissions = strings(manifest.permissions);
  if (permissions === undefined) problems.push("permissions must be a list of strings");
  for (const permission of permissions ?? []) {
    if (!ALLOWED_PERMISSIONS.includes(permission)) {
      problems.push(`permission "${permission}" is not on the allow-list in tools/manifest-check.ts`);
    }
  }
  const lists: [string, string, readonly string[]][] = [
    ["host_permissions", "host permission", ALLOWED_HOST_PERMISSIONS],
    ["optional_host_permissions", "optional host permission", ALLOWED_OPTIONAL_HOST_PERMISSIONS],
    ["optional_permissions", "optional permission", []],
  ];
  for (const [key, label, allowed] of lists) {
    const hosts = strings(manifest[key]);
    if (hosts === undefined) problems.push(`${key} must be a list of strings`);
    for (const host of hosts ?? []) {
      if (!allowed.includes(host)) {
        problems.push(`${label} "${host}" is not on the allow-list in tools/manifest-check.ts`);
      }
    }
  }

  const policy = JSON.stringify(manifest.content_security_policy ?? "");
  if (/unsafe-eval|unsafe-inline|https?:/.test(policy)) {
    problems.push("content_security_policy must not allow eval, inline scripts or remote sources");
  }

  // __MSG_name__ strings come from _locales, written from the catalogue
  // by the build (#654); each needs a message in the default locale.
  const named = JSON.stringify(manifest).match(/__MSG_[A-Za-z0-9_@]+__/g) ?? [];
  if (named.length > 0 || manifest.default_locale !== undefined) {
    const locale = manifest.default_locale;
    const path = `_locales/${String(locale)}/messages.json`;
    const text = typeof locale === "string" ? files.read(path) : undefined;
    if (typeof locale !== "string") {
      problems.push("default_locale is missing, which __MSG_ names need");
    } else if (text === undefined) {
      problems.push(`${path} is not in the build`);
    } else {
      let messages: unknown;
      try {
        messages = JSON.parse(text);
      } catch {
        messages = undefined;
      }
      for (const name of new Set(named)) {
        const key = name.slice("__MSG_".length, -2);
        const message = isObject(messages) ? messages[key] : undefined;
        if (!isObject(message) || typeof message.message !== "string" || message.message === "") {
          problems.push(`${name} has no message in ${path}`);
        }
      }
    }
  }

  for (const page of pages) {
    const html = files.read(page) ?? "";
    for (const reference of pageReferences(html)) {
      if (/^[a-z][a-z0-9+.-]*:|^\/\//i.test(reference)) {
        problems.push(`${page} loads ${reference} from outside the extension`);
      } else if (!files.exists(dirname(page) + reference)) {
        problems.push(`${page} loads ${reference}, which is not in the build`);
      }
    }
  }

  return problems;
}

// What the download page offers from a GitHub release (#600). The desktop
// workflow attaches the installers and the extension zip to each release;
// an artefact a release doesn't have is left off the page rather than
// shown as a dead link.

export interface ReleaseAsset {
  name: string;
  browser_download_url: string;
  size: number;
}

export interface Release {
  tag_name: string;
  name: string | null;
  html_url: string;
  published_at: string | null;
  draft: boolean;
  prerelease: boolean;
  assets: ReleaseAsset[];
}

export interface Download {
  platform: string;
  format: string;
  name: string;
  url: string;
  size: number;
}

// In the order the page lists them. The first rule an asset matches wins.
const RULES: { platform: string; format: string; test: RegExp }[] = [
  { platform: "macOS", format: "Disk image (.dmg)", test: /\.dmg$/i },
  { platform: "Windows", format: "Installer (.msi)", test: /\.msi$/i },
  { platform: "Windows", format: "Installer (.exe)", test: /\.exe$/i },
  { platform: "Linux", format: "AppImage", test: /\.AppImage$/i },
  { platform: "Linux", format: "Debian package (.deb)", test: /\.deb$/i },
  { platform: "Chrome extension", format: "Zip to load unpacked", test: /^ingenious-extension-.*\.zip$/i },
  { platform: "Android", format: "App package (.apk)", test: /\.apk$/i },
];

export function pickDownloads(release: Release | null): Download[] {
  if (!release || release.draft) return [];
  const found: Download[] = [];
  for (const rule of RULES) {
    for (const asset of release.assets) {
      if (!rule.test.test(asset.name)) continue;
      if (found.some((d) => d.name === asset.name)) continue;
      found.push({
        platform: rule.platform,
        format: rule.format,
        name: asset.name,
        url: asset.browser_download_url,
        size: asset.size,
      });
    }
  }
  return found;
}

export function formatSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

// The build's environment, read without Node's type declarations.
const env = (globalThis as { process?: { env: Record<string, string | undefined> } }).process?.env ?? {};

// The latest published release, or null when there is none or GitHub
// can't be reached. GITHUB_TOKEN, when set, raises the API's rate limit.
export async function latestRelease(repository: string, token = env.GITHUB_TOKEN): Promise<Release | null> {
  const api = repository.replace("https://github.com/", "https://api.github.com/repos/");
  const headers: Record<string, string> = { accept: "application/vnd.github+json" };
  if (token) headers.authorization = `Bearer ${token}`;
  try {
    const response = await fetch(`${api}/releases/latest`, { headers, signal: AbortSignal.timeout(15_000) });
    if (response.status === 404) return null;
    if (!response.ok) {
      console.warn(`downloads: GitHub answered ${response.status} for the latest release`);
      return null;
    }
    return (await response.json()) as Release;
  } catch (error) {
    console.warn(`downloads: could not reach GitHub for the latest release: ${error}`);
    return null;
  }
}

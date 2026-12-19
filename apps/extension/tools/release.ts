// Helpers for `npm run package` (#584): the release version from the
// workspace, the manifest version Chrome accepts for it, and a small zip
// writer, so packaging needs no archive tool or package (ADR 0031).

/** The version in server/Cargo.toml, the one every release carries. */
export function workspaceVersion(cargoToml: string): string | undefined {
  let section = "";
  for (const raw of cargoToml.split("\n")) {
    const line = raw.trim();
    const header = /^\[([^\]]+)\]$/.exec(line);
    if (header) {
      section = header[1]!.trim();
      continue;
    }
    if (section !== "workspace.package" && section !== "package") continue;
    const found = /^version\s*=\s*"([^"]+)"/.exec(line);
    if (found) return found[1];
  }
  return undefined;
}

export interface ManifestVersion {
  /** One to four dot-separated numbers, as Chrome requires. */
  version: string;
  /** The full release version, shown to people, when it has a pre-release part. */
  version_name?: string;
}

/**
 * Chrome's version field takes only numbers, so a pre-release such as
 * 2.0.0-beta.1 keeps 2.0.0 as the version and the full text as the
 * version_name shown in chrome://extensions.
 */
export function manifestVersion(release: string): ManifestVersion | undefined {
  const found = /^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$/.exec(release);
  if (!found) return undefined;
  const numbers = [found[1]!, found[2]!, found[3]!];
  if (numbers.some((part) => part.length > 1 && part.startsWith("0"))) return undefined;
  if (numbers.some((part) => Number(part) > 65535)) return undefined;
  const version = numbers.join(".");
  return found[4] ? { version, version_name: release } : { version };
}

/** The tag a release of this version is made from, as in desktop.yml. */
export function tagFor(release: string): string {
  return `v${release}`;
}

export interface ZipEntry {
  /** A forward-slash path inside the archive. */
  name: string;
  data: Uint8Array;
}

export interface Compression {
  deflate(data: Uint8Array): Uint8Array;
  crc32(data: Uint8Array): number;
}

// 1980-01-01 00:00, the earliest DOS date: every build of the same files
// gives the same bytes.
const DOS_TIME = 0;
const DOS_DATE = (0 << 9) | (1 << 5) | 1;

class Bytes {
  private parts: Uint8Array[] = [];
  length = 0;

  u16(value: number): void {
    this.push(new Uint8Array([value & 0xff, (value >>> 8) & 0xff]));
  }

  u32(value: number): void {
    this.push(new Uint8Array([value & 0xff, (value >>> 8) & 0xff, (value >>> 16) & 0xff, (value >>> 24) & 0xff]));
  }

  push(bytes: Uint8Array): void {
    this.parts.push(bytes);
    this.length += bytes.length;
  }

  join(): Uint8Array {
    const out = new Uint8Array(this.length);
    let at = 0;
    for (const part of this.parts) {
      out.set(part, at);
      at += part.length;
    }
    return out;
  }
}

/**
 * Writes a zip archive of the entries, sorted by name, each deflated when
 * that makes it smaller and stored otherwise.
 */
export function zip(entries: readonly ZipEntry[], compression: Compression): Uint8Array {
  const sorted = [...entries].sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
  const names = new Set<string>();
  const body = new Bytes();
  const directory = new Bytes();
  const encoder = new TextEncoder();

  for (const entry of sorted) {
    if (entry.name === "" || entry.name.startsWith("/") || entry.name.includes("\\") || entry.name.split("/").includes("..")) {
      throw new Error(`zip: "${entry.name}" is not a relative path`);
    }
    if (names.has(entry.name)) throw new Error(`zip: "${entry.name}" is listed twice`);
    names.add(entry.name);

    const name = encoder.encode(entry.name);
    const crc = compression.crc32(entry.data) >>> 0;
    const deflated = compression.deflate(entry.data);
    const stored = deflated.length >= entry.data.length;
    const data = stored ? entry.data : deflated;
    const method = stored ? 0 : 8;
    const offset = body.length;

    body.u32(0x04034b50);
    body.u16(20); // version needed
    body.u16(0x0800); // names are UTF-8
    body.u16(method);
    body.u16(DOS_TIME);
    body.u16(DOS_DATE);
    body.u32(crc);
    body.u32(data.length);
    body.u32(entry.data.length);
    body.u16(name.length);
    body.u16(0);
    body.push(name);
    body.push(data);

    directory.u32(0x02014b50);
    directory.u16(20); // made by
    directory.u16(20); // version needed
    directory.u16(0x0800);
    directory.u16(method);
    directory.u16(DOS_TIME);
    directory.u16(DOS_DATE);
    directory.u32(crc);
    directory.u32(data.length);
    directory.u32(entry.data.length);
    directory.u16(name.length);
    directory.u16(0); // extra
    directory.u16(0); // comment
    directory.u16(0); // disk
    directory.u16(0); // internal attributes
    directory.u32(0); // external attributes
    directory.u32(offset);
    directory.push(name);
  }

  if (sorted.length > 0xffff || body.length + directory.length > 0xffffffff) {
    throw new Error("zip: too large for a zip without the zip64 extension");
  }
  const start = body.length;
  const size = directory.length;
  body.push(directory.join());
  body.u32(0x06054b50);
  body.u16(0);
  body.u16(0);
  body.u16(sorted.length);
  body.u16(sorted.length);
  body.u32(size);
  body.u32(start);
  body.u16(0);
  return body.join();
}

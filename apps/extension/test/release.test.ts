import assert from "node:assert/strict";
import { test } from "node:test";
import { manifestVersion, tagFor, workspaceVersion, zip, type Compression } from "../tools/release.js";

test("the release version comes from the workspace package", () => {
  const toml = '[workspace]\nmembers = ["a"]\n\n[workspace.package]\nversion = "2.0.1"\nedition = "2021"\n\n[workspace.dependencies]\nversion = "9"\n';
  assert.equal(workspaceVersion(toml), "2.0.1");
  assert.equal(workspaceVersion('[package]\nname = "x"\nversion = "0.3.0"\n'), "0.3.0");
  assert.equal(workspaceVersion('[dependencies]\nversion = "1"\n'), undefined);
});

test("Chrome's version keeps the numbers and names a pre-release", () => {
  assert.deepEqual(manifestVersion("0.1.0"), { version: "0.1.0" });
  assert.deepEqual(manifestVersion("2.0.0-beta.1"), { version: "2.0.0", version_name: "2.0.0-beta.1" });
  assert.deepEqual(manifestVersion("2.0.0+build.7"), { version: "2.0.0" });
  assert.equal(manifestVersion("2.0"), undefined);
  assert.equal(manifestVersion("01.0.0"), undefined);
  assert.equal(manifestVersion("70000.0.0"), undefined);
  assert.equal(tagFor("2.0.0"), "v2.0.0");
});

const table = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
function crc32(data: Uint8Array): number {
  let c = 0xffffffff;
  for (const byte of data) c = table[(c ^ byte) & 0xff]! ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
const store: Compression = { deflate: (data) => data, crc32 };

interface Read {
  name: string;
  method: number;
  crc: number;
  data: Uint8Array;
}

// Reads the archive back through its central directory, as unzip does.
function unzip(bytes: Uint8Array): Read[] {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const end = bytes.length - 22;
  assert.equal(view.getUint32(end, true), 0x06054b50, "end of central directory");
  const count = view.getUint16(end + 10, true);
  let at = view.getUint32(end + 16, true);
  const decoder = new TextDecoder();
  const found: Read[] = [];
  for (let i = 0; i < count; i++) {
    assert.equal(view.getUint32(at, true), 0x02014b50, "central directory entry");
    const method = view.getUint16(at + 10, true);
    const crc = view.getUint32(at + 16, true);
    const size = view.getUint32(at + 20, true);
    const nameLength = view.getUint16(at + 28, true);
    const offset = view.getUint32(at + 42, true);
    const name = decoder.decode(bytes.subarray(at + 46, at + 46 + nameLength));
    assert.equal(view.getUint32(offset, true), 0x04034b50, "local header");
    const localName = view.getUint16(offset + 26, true);
    const extra = view.getUint16(offset + 28, true);
    const start = offset + 30 + localName + extra;
    found.push({ name, method, crc, data: bytes.subarray(start, start + size) });
    at += 46 + nameLength;
  }
  return found;
}

test("the zip lists every file, sorted, with its checksum", () => {
  const encoder = new TextEncoder();
  const bytes = zip(
    [
      { name: "sidepanel/index.html", data: encoder.encode("<p>hi</p>") },
      { name: "manifest.json", data: encoder.encode('{"manifest_version":3}') },
      { name: "empty.txt", data: new Uint8Array() },
    ],
    store,
  );
  const files = unzip(bytes);
  assert.deepEqual(
    files.map((file) => file.name),
    ["empty.txt", "manifest.json", "sidepanel/index.html"],
  );
  for (const file of files) {
    assert.equal(file.method, 0);
    assert.equal(file.crc, crc32(file.data));
  }
  assert.equal(new TextDecoder().decode(files[2]!.data), "<p>hi</p>");
  // The CRC of "123456789" is the standard check value.
  assert.equal(crc32(encoder.encode("123456789")), 0xcbf43926);
});

test("a file is deflated only when that makes it smaller", () => {
  // Halves long files and makes short ones one byte longer, as deflate can.
  const half: Compression = {
    deflate: (data) => (data.length > 4 ? data.subarray(0, Math.floor(data.length / 2)) : new Uint8Array(data.length + 1)),
    crc32,
  };
  const files = unzip(zip([{ name: "a.js", data: new Uint8Array(10) }, { name: "b.js", data: new Uint8Array(1) }], half));
  assert.equal(files[0]!.method, 8);
  assert.equal(files[0]!.data.length, 5);
  assert.equal(files[1]!.method, 0);
});

test("the same files give the same bytes", () => {
  const entries = [{ name: "a.js", data: new TextEncoder().encode("x") }];
  assert.deepEqual(zip(entries, store), zip([...entries], store));
});

test("the zip refuses paths outside the archive and repeated names", () => {
  const data = new Uint8Array(1);
  for (const name of ["", "/abs.js", "../up.js", "a/../../b.js", "win\\path.js"]) {
    let threw = false;
    try {
      zip([{ name, data }], store);
    } catch {
      threw = true;
    }
    assert.ok(threw, name);
  }
  let threw = false;
  try {
    zip([{ name: "a.js", data }, { name: "a.js", data }], store);
  } catch {
    threw = true;
  }
  assert.ok(threw);
});

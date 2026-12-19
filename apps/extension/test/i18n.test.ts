import assert from "node:assert/strict";
import { test } from "node:test";
import { LANGUAGE_KEY, currentLanguage, fill, loadStrings, pickLanguage, readHostLanguage, t, useStrings } from "../src/lib/i18n.js";
import { hostLanguage, storedLanguage, syncLanguage } from "../src/lib/language.js";
import { build, chromeFolder } from "../tools/locales.js";
import { ENGLISH } from "./english.js";
import { fakeFetch, fakeStorage } from "./fake.js";

const LANGUAGES = [
  { code: "en", coverage: 1 },
  { code: "es", coverage: 1 },
  { code: "ta", coverage: 0.4 },
  { code: "zh-Hans", coverage: 0.95 },
  { code: "pt", coverage: 1 },
];

test("a key shows in the chosen language, else English, else as the key", () => {
  useStrings({ "extension.a": "Hello {name}", "extension.b": "Only English" }, "es", { "extension.a": "Hola {name}" });
  assert.equal(t("extension.a", { name: "Ana" }), "Hola Ana");
  assert.equal(t("extension.b"), "Only English");
  assert.equal(t("extension.missing"), "extension.missing");
  assert.equal(currentLanguage(), "es");
  useStrings(ENGLISH);
});

test("placeholders are filled once, and unknown ones stay", () => {
  assert.equal(fill("{a} and {b}", { a: "{b}" }), "{b} and {b}");
  assert.equal(fill("At {host}.", { host: "http://x" }), "At http://x.");
  assert.equal(fill("{toString}", {}), "{toString}");
});

test("the host's choice comes first, then the browser's language when enough is translated", () => {
  assert.equal(pickLanguage("es", "fr-FR", LANGUAGES), "es");
  assert.equal(pickLanguage("ta", "es-ES", LANGUAGES), "ta", "a choice made on the host is followed however little is translated");
  assert.equal(pickLanguage(undefined, "ta-IN", LANGUAGES), "en", "a browser language below 90% isn't picked");
  assert.equal(pickLanguage(undefined, "es-419", LANGUAGES), "es");
  assert.equal(pickLanguage(undefined, "zh-CN", LANGUAGES), "zh-Hans");
  assert.equal(pickLanguage(undefined, "pt-BR", LANGUAGES), "pt");
  assert.equal(pickLanguage("xx", undefined, LANGUAGES), "en");
  assert.equal(pickLanguage(undefined, undefined, LANGUAGES), "en");
});

test("the strings load from the files the build wrote", async () => {
  const files: Record<string, unknown> = {
    "i18n/languages.json": LANGUAGES,
    "i18n/en.json": { "extension.x": "Send" },
    "i18n/es.json": { "extension.x": "Enviar" },
  };
  const readJson = async (path: string) => {
    if (!(path in files)) throw new Error("missing");
    return files[path];
  };
  assert.equal(await loadStrings({ readJson, hostChoice: async () => "es", browser: "en-US" }), "es");
  assert.equal(t("extension.x"), "Enviar");
  assert.equal(await loadStrings({ readJson, hostChoice: async () => undefined, browser: "en-US" }), "en");
  assert.equal(t("extension.x"), "Send");
  assert.equal(await loadStrings({ readJson, hostChoice: async () => "zh-Hans", browser: undefined }), "zh-Hans");
  assert.equal(t("extension.x"), "Send", "a language whose file is missing shows English");
  useStrings(ENGLISH);
});

test("the host's language is read with the device token and kept", async () => {
  const pairing = { host: "http://127.0.0.1:3917", deviceId: "d1", token: "tok", pairedAt: 1 };
  let language: unknown = { language: "es" };
  const host = fakeFetch(() => (language === "down" ? "down" : { status: 200, body: language }));
  const storage = fakeStorage();
  assert.equal(await hostLanguage(host.fetch, pairing), "es");
  assert.equal(host.sent[0]!.url, "http://127.0.0.1:3917/api/settings/interface");
  assert.equal(host.sent[0]!.headers.authorization, "Bearer tok");

  assert.equal(await syncLanguage(host.fetch, storage, pairing), true);
  assert.equal(storage.items[LANGUAGE_KEY], "es");
  assert.equal(await syncLanguage(host.fetch, storage, pairing), false, "nothing changed");
  language = "down";
  assert.equal(await syncLanguage(host.fetch, storage, pairing), false);
  assert.equal(await storedLanguage(storage), "es", "a host that doesn't answer leaves the language");
  language = {};
  assert.equal(await syncLanguage(host.fetch, storage, pairing), true);
  assert.equal(await storedLanguage(storage), undefined, "nobody chose one, so the browser's language is used");
});

test("only a language code is taken from the host", () => {
  assert.equal(readHostLanguage({ language: "zh-Hans" }), "zh-Hans");
  assert.equal(readHostLanguage({ language: "../../x" }), undefined);
  assert.equal(readHostLanguage({ language: 3 }), undefined);
  assert.equal(readHostLanguage(null), undefined);
});

test("the build takes the extension's keys from each catalogue", () => {
  const built = build({
    en: {
      "extension.manifest.name": "Ingenious",
      "extension.manifest.description": "Costs $5",
      "extension.manifest.actionTitle": "Open",
      "extension.chat.send": "Send",
      "chat.other": "Not the extension's",
    },
    es: { "extension.manifest.description": "Cuesta $5", "extension.chat.send": "Enviar" },
    "zh-Hans": { "extension.chat.send": "发送" },
    ml: { "extension.manifest.name": "Ingenious" },
    xx: {},
  });
  assert.deepEqual(Object.keys(built.strings.en!), [
    "extension.chat.send",
    "extension.manifest.actionTitle",
    "extension.manifest.description",
    "extension.manifest.name",
  ]);
  assert.deepEqual(built.strings.es, { "extension.chat.send": "Enviar", "extension.manifest.description": "Cuesta $5" });
  assert.deepEqual(
    built.languages.map((language) => [language.code, language.coverage]),
    [["en", 1], ["es", 0.5], ["ml", 0.25], ["xx", 0], ["zh-Hans", 0.25]],
  );
  assert.deepEqual(Object.keys(built.chrome).sort(), ["en", "es", "ml"], "no folder Chrome doesn't know, and none without a manifest string");
  assert.deepEqual(built.chrome.es, { extension_manifest_description: { message: "Cuesta $$5" } });
  assert.equal(chromeFolder("zh-Hans"), "zh_CN");
  assert.equal(chromeFolder("pt-BR"), "pt_BR");
  assert.equal(chromeFolder("xx"), undefined);
});

test("the build needs the manifest's strings in English", () => {
  let threw = false;
  try {
    build({ en: { "extension.chat.send": "Send" } });
  } catch {
    threw = true;
  }
  assert.ok(threw);
});

test("the catalogue has the manifest's strings in English", () => {
  for (const key of ["extension.manifest.name", "extension.manifest.description", "extension.manifest.actionTitle"]) {
    assert.ok(ENGLISH[key], key);
  }
});

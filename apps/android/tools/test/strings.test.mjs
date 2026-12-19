import assert from "node:assert/strict";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { badKey, build, escapeAndroid, readCatalogues, resourceName, valuesFolder } from "../strings.mjs";

test("a key maps to a resource name and back", () => {
  assert.equal(resourceName("android.pair.wrongCode"), "android_pair_wrongCode");
  assert.equal(badKey("android.pair.wrongCode"), null);
  assert.notEqual(badKey("android.pair.wrong_code"), null);
  assert.notEqual(badKey("android.title"), null);
});

test("codes map to Android's resource qualifiers", () => {
  assert.equal(valuesFolder("en"), "values");
  assert.equal(valuesFolder("ta"), "values-ta");
  assert.equal(valuesFolder("zh-Hans"), "values-b+zh+Hans");
  assert.equal(valuesFolder("pt-BR"), "values-b+pt+BR");
});

test("text is escaped for a string resource", () => {
  assert.equal(escapeAndroid(`It's "here" & <b>`), `It\\'s \\"here\\" &amp; &lt;b&gt;`);
  assert.equal(escapeAndroid("@home"), "\\@home");
  assert.equal(escapeAndroid("a\nb"), "a\\nb");
});

test("only the app's keys are written, with counted ones as plurals", () => {
  const { files, codes, problems } = build({
    en: {
      "android.inbox.title": "Inbox",
      "android.inbox.unread.one": "{count} unread",
      "android.inbox.unread.other": "{count} unread",
      "chat.title": "Chat",
    },
    es: { "android.inbox.title": "Bandeja" },
    fr: { "chat.title": "Discussion" },
  });
  assert.deepEqual(problems, []);
  assert.deepEqual(codes, ["en", "es"]);
  const en = files["values/strings.xml"];
  assert.match(en, /<string name="android_inbox_title">Inbox<\/string>/);
  assert.match(en, /<plurals name="android_inbox_unread">/);
  assert.match(en, /<item quantity="one">\{count\} unread<\/item>/);
  assert.doesNotMatch(en, /chat_title/);
  assert.match(files["values-es/strings.xml"], /Bandeja/);
  assert.equal(files["values-fr/strings.xml"], undefined);
  assert.match(files["xml/locales_config.xml"], /<locale android:name="es" \/>/);
});

test("keys the app can't use are reported", () => {
  const { problems } = build({
    en: { "android.pair.bad_name": "x", "android.list.items.one": "one" },
    es: { "android.only.spanish": "solo" },
  });
  assert.equal(problems.length, 3);
});

test("the shared catalogue builds", () => {
  const locales = fileURLToPath(new URL("../../../../locales", import.meta.url));
  const { problems, codes } = build(readCatalogues(locales));
  assert.deepEqual(problems, []);
  assert.ok(codes.includes("en"));
});

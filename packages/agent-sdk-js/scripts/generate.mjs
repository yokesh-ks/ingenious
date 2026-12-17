// Generates src/events.ts from the agent event protocol's JSON Schema
// (docs/protocol/agent-events.schema.json, issue #659): the TypeScript
// types and the shapes the parser checks events against. Run it after the
// schema changes; `--check` fails when src/events.ts is out of date.
//
// Usage: node scripts/generate.mjs [--check]

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const schemaPath = join(here, "../../../docs/protocol/agent-events.schema.json");
const outPath = join(here, "../src/events.ts");

/** The keywords the parser understands. A schema that uses another fails
 * here, so nobody ships a parser that ignores part of the protocol. */
const KNOWN = new Set([
  "$schema", "$id", "$ref", "$defs", "title", "description", "type", "const",
  "enum", "oneOf", "required", "properties", "minimum",
]);

function checkKeywords(node, where) {
  if (Array.isArray(node)) {
    node.forEach((item, i) => checkKeywords(item, `${where}[${i}]`));
    return;
  }
  if (node === null || typeof node !== "object") return;
  for (const [key, value] of Object.entries(node)) {
    if (!KNOWN.has(key)) throw new Error(`${where} uses "${key}", which the generator does not know`);
    if (key === "properties" || key === "$defs") {
      for (const [name, sub] of Object.entries(value)) checkKeywords(sub, `${where}.${key}.${name}`);
    } else if (key === "oneOf") {
      checkKeywords(value, `${where}.oneOf`);
    }
  }
}

const pascal = (name) =>
  name.replace(/(^|_)([a-z])/g, (_, __, c) => c.toUpperCase()).replace(/^[a-z]/, (c) => c.toUpperCase());

const literal = (value) => JSON.stringify(value);

function tsType(schema, indent = "") {
  if (schema.$ref) return pascal(schema.$ref.replace("#/$defs/", ""));
  if ("const" in schema) return literal(schema.const);
  if (schema.enum) return schema.enum.map(literal).join(" | ");
  if (schema.oneOf) return schema.oneOf.map((s) => tsType(s, indent)).join(" | ");
  if (schema.properties) return objectType(schema, indent);
  const types = [].concat(schema.type ?? []);
  if (types.length === 0) return "unknown";
  return types
    .map((t) => ({ integer: "number", number: "number", string: "string", boolean: "boolean", null: "null" })[t] ?? "unknown")
    .join(" | ");
}

function objectType(schema, indent) {
  const required = new Set(schema.required ?? []);
  const inner = indent + "  ";
  const lines = Object.entries(schema.properties).map(([name, sub]) => {
    const doc = sub.description ? `${inner}/** ${sub.description} */\n` : "";
    return `${doc}${inner}${name}${required.has(name) ? "" : "?"}: ${tsType(sub, inner)};`;
  });
  return `{\n${lines.join("\n")}\n${indent}}`;
}

export function generate(schema) {
  checkKeywords(schema, "schema");
  const out = [];
  out.push("// Generated from docs/protocol/agent-events.schema.json by");
  out.push("// scripts/generate.mjs. Do not edit; run `npm run generate`.");
  out.push("");
  out.push(`/** The protocol version these types follow. */`);
  out.push(`export const PROTOCOL_VERSION = ${literal(schema.properties.v.const)};`);
  out.push("");
  for (const [name, def] of Object.entries(schema.$defs ?? {})) {
    out.push(`export type ${pascal(name)} = ${tsType(def)};`);
    out.push("");
  }
  const envelopeProps = Object.fromEntries(
    Object.entries(schema.properties).filter(([name]) => name !== "type" && name !== "v"),
  );
  out.push("/** What every event carries. Clients check the major version of `v`. */");
  out.push("export interface Envelope {");
  out.push("  /** Protocol version, `major.minor` */");
  out.push("  v: string;");
  for (const [name, sub] of Object.entries(envelopeProps)) {
    if (sub.description) out.push(`  /** ${sub.description} */`);
    out.push(`  ${name}: ${tsType(sub)};`);
  }
  out.push("}");
  out.push("");
  const names = [];
  for (const event of schema.oneOf) {
    const name = `${pascal(event.title)}Event`;
    names.push(name);
    out.push(`export type ${name} = ${objectType({ ...event, required: ["type", ...event.required] }, "")};`);
    out.push("");
  }
  out.push("/** One event of an agent run, without its envelope. */");
  out.push(`export type AgentEvent =\n  | ${names.join("\n  | ")};`);
  out.push("");
  out.push("/** One event of an agent run, as the stream sends it. */");
  out.push("export type AgentEventEnvelope = Envelope & AgentEvent;");
  out.push("");
  out.push("/** Every event type this version knows. */");
  out.push(`export const EVENT_TYPES = ${literal(schema.oneOf.map((e) => e.title))} as const;`);
  out.push("");
  out.push("export type AgentEventType = (typeof EVENT_TYPES)[number];");
  out.push("");
  out.push("/** The schema the parser checks events against. */");
  out.push(`export const SCHEMA = ${JSON.stringify(
    { required: schema.required, properties: schema.properties, $defs: schema.$defs, oneOf: schema.oneOf },
    null,
    2,
  )} as const;`);
  out.push("");
  return out.join("\n");
}

const isMain = process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1];
if (isMain) {
  const text = generate(JSON.parse(readFileSync(schemaPath, "utf8")));
  if (process.argv.includes("--check")) {
    if (readFileSync(outPath, "utf8") !== text) {
      console.error("src/events.ts is out of date: run npm run generate");
      process.exit(1);
    }
  } else {
    writeFileSync(outPath, text);
  }
}

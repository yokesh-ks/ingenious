// Checks a value against the part of JSON Schema the protocol uses. The
// generator refuses a schema that uses any other keyword.

import { SCHEMA } from "./events.js";

type Schema = {
  readonly $ref?: string;
  readonly type?: string | readonly string[];
  readonly const?: unknown;
  readonly enum?: readonly unknown[];
  readonly oneOf?: readonly Schema[];
  readonly required?: readonly string[];
  readonly properties?: { readonly [name: string]: Schema };
  readonly minimum?: number;
};

const DEFS = SCHEMA.$defs as { readonly [name: string]: Schema };

function typeOk(type: string, value: unknown): boolean {
  switch (type) {
    case "string":
      return typeof value === "string";
    case "integer":
      return typeof value === "number" && Number.isInteger(value);
    case "number":
      return typeof value === "number" && Number.isFinite(value);
    case "boolean":
      return typeof value === "boolean";
    case "null":
      return value === null;
    case "object":
      return typeof value === "object" && value !== null && !Array.isArray(value);
    case "array":
      return Array.isArray(value);
    default:
      return false;
  }
}

/** The first way `value` breaks `schema`, or `null` when it doesn't. */
export function problem(schema: Schema, value: unknown, at = "event"): string | null {
  if (schema.$ref) {
    const def = DEFS[schema.$ref.replace("#/$defs/", "")];
    return def ? problem(def, value, at) : `${at}: unknown $ref ${schema.$ref}`;
  }
  if (schema.type !== undefined) {
    const types = typeof schema.type === "string" ? [schema.type] : schema.type;
    if (!types.some((t) => typeOk(t, value))) return `${at} should be ${types.join(" or ")}`;
  }
  if ("const" in schema && value !== schema.const) return `${at} should be ${JSON.stringify(schema.const)}`;
  if (schema.enum && !schema.enum.includes(value)) {
    return `${at} should be one of ${schema.enum.map((v) => JSON.stringify(v)).join(", ")}`;
  }
  if (schema.minimum !== undefined && typeof value === "number" && value < schema.minimum) {
    return `${at} should be at least ${schema.minimum}`;
  }
  if (schema.oneOf) {
    const fits = schema.oneOf.filter((s) => problem(s, value, at) === null).length;
    if (fits !== 1) return `${at} matches ${fits} of its ${schema.oneOf.length} forms, not one`;
  }
  if (schema.required || schema.properties) {
    if (!typeOk("object", value)) return `${at} should be an object`;
    const object = value as Record<string, unknown>;
    for (const name of schema.required ?? []) {
      if (!(name in object)) return `${at}.${name} is missing`;
    }
    for (const [name, sub] of Object.entries(schema.properties ?? {})) {
      if (name in object) {
        const found = problem(sub, object[name], `${at}.${name}`);
        if (found) return found;
      }
    }
  }
  return null;
}

export type { Schema };

import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { parseAst } from "rolldown/parseAst";

/**
 * No component or hook talks to the host while it renders (#772, PRD §5.1):
 * every host call, fetch or socket sits inside a function (a query or
 * mutation, an effect, a handler) rather than in the body that React runs
 * on each draw. The lint rule keeps raw network calls inside src/host; this
 * keeps host calls out of render.
 */
const SRC = path.resolve(import.meta.dirname, "..");
const HOST_METHODS = new Set(["get", "post", "put", "patch", "delete", "download", "request"]);
const SKIP = [
  `${path.sep}host${path.sep}`,
  `${path.sep}test${path.sep}`,
  `${path.sep}protocol${path.sep}`,
];

function sourceFiles(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) return sourceFiles(full);
    return /\.tsx?$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name) ? [full] : [];
  });
}

type Node = { type: string; start: number; [key: string]: unknown };
const isNode = (value: unknown): value is Node =>
  typeof value === "object" && value !== null && typeof (value as Node).type === "string";
const FUNCTIONS = new Set(["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"]);
const name = (node: unknown) =>
  isNode(node) && node.type === "Identifier" ? (node.name as string) : null;

/** A function React runs to draw: a component (Capitalised) or a hook (useSomething). */
const drawsOnRender = (fn: string | null) =>
  fn !== null && (/^[A-Z]/.test(fn) || /^use[A-Z]/.test(fn));

/** Whether `node` reaches the network: host.get(...), client.post(...), fetch(...), new WebSocket(...). */
function isIo(node: Node): string | null {
  const callee = node.callee as Node | undefined;
  if (node.type === "CallExpression" && callee) {
    if (name(callee) === "fetch") return "fetch";
    if (callee.type === "MemberExpression" && !callee.computed) {
      const target = name(callee.object);
      const method = name(callee.property);
      if (target && method && /^(host|client)$/i.test(target) && HOST_METHODS.has(method))
        return `${target}.${method}`;
    }
  }
  if (node.type === "NewExpression" && callee) {
    const made = name(callee);
    if (made && /^(WebSocket|EventSource|XMLHttpRequest)$/.test(made)) return `new ${made}`;
  }
  return null;
}

/** The I/O calls made straight from a component's or hook's body, as "file:line call in Name". */
export function ioInRender(file: string, text: string): string[] {
  const program = parseAst(
    text,
    { lang: file.endsWith("x") ? "tsx" : "ts" },
    file,
  ) as unknown as Node;
  const found: string[] = [];
  const lineOf = (offset: number) => text.slice(0, offset).split("\n").length;
  // `owner` is the nearest enclosing function's name, or null for a callback or module code.
  const visit = (node: Node, owner: string | null, declared: string | null) => {
    let inside = owner;
    if (FUNCTIONS.has(node.type)) inside = name(node.id) ?? declared;
    const io = isIo(node);
    if (io && drawsOnRender(inside))
      found.push(`${path.relative(SRC, file)}:${lineOf(node.start)} ${io} in ${inside}`);
    for (const [key, value] of Object.entries(node)) {
      if (key === "type") continue;
      // A function assigned to a named variable takes that name; any other nested function is a callback.
      const nextDeclared =
        node.type === "VariableDeclarator" && key === "init" ? name(node.id) : null;
      for (const child of Array.isArray(value) ? value : [value])
        if (isNode(child))
          visit(child, FUNCTIONS.has(child.type) && !nextDeclared ? null : inside, nextDeclared);
    }
  };
  visit(program, null, null);
  return found;
}

describe("no fetching in render", () => {
  it("finds a host call made straight from a component body", () => {
    const bad = "function Page() { const host = useHost(); host.get('/api/x'); return null; }";
    const good =
      "function Page() { const host = useHost(); useQuery({ queryFn: () => host.get('/api/x') }); return null; }";
    expect(ioInRender("page.tsx", bad)).toEqual(["../page.tsx:1 host.get in Page"]);
    expect(ioInRender("page.tsx", good)).toEqual([]);
  });

  it("holds for every screen and hook in the app", () => {
    const files = sourceFiles(SRC).filter((file) => !SKIP.some((part) => file.includes(part)));
    expect(files.length).toBeGreaterThan(100);
    const found = files.flatMap((file) => ioInRender(file, readFileSync(file, "utf8")));
    expect(found).toEqual([]);
  });
});

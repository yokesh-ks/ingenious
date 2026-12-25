#!/usr/bin/env node
"use strict";

const fs = require("fs");
const path = require("path");
const { spawn, execFile } = require("child_process");

const PLATFORM_BINARIES = {
  "darwin-arm64": path.join(__dirname, "platforms", "darwin-arm64", "ingenious-server"),
  "darwin-x64":   path.join(__dirname, "platforms", "darwin-x64",   "ingenious-server"),
  "linux-x64":    path.join(__dirname, "platforms", "linux-x64",    "ingenious-server"),
  "win32-x64":    path.join(__dirname, "platforms", "win32-x64",    "ingenious-server.exe"),
};

const SUPPORTED_ARCHES = ["arm64", "x64"];

const SERVER_READY_RE = /ingenious server listening on (https?:\/\/\S+)/i;

function platformKey() {
  const arch = process.arch;
  if (!SUPPORTED_ARCHES.includes(arch)) {
    console.error(`error: unsupported architecture '${arch}'`);
    console.error("Supported architectures: " + SUPPORTED_ARCHES.join(", "));
    process.exit(1);
  }
  return `${process.platform}-${arch}`;
}

function parseArgs(argv) {
  const args = argv.slice(2);
  let noOpen = false;
  const serverArgs = [];

  for (let i = 0; i < args.length; i++) {
    if (args[i] === "--no-open") {
      noOpen = true;
    } else if (args[i] === "--port" && i + 1 < args.length) {
      serverArgs.push(args[i], args[i + 1]);
      i++;
    } else {
      serverArgs.push(args[i]);
    }
  }

  return { noOpen, serverArgs };
}

function openBrowser(url) {
  const opener =
    process.platform === "darwin" ? "open" :
    process.platform === "win32"  ? "start" :
    "xdg-open";

  const args = process.platform === "win32" ? ["", url] : [url];
  execFile(opener, args, { shell: process.platform === "win32" }, (err) => {
    if (err) {
      console.error(`warning: could not open browser: ${err.message}`);
    }
  });
}

// The skills that ship with Ingenious (PRD §6.1 Skills), unless the user
// passed their own folder.
const BUILTIN_SKILLS = path.join(__dirname, "..", "skills", "builtin");

function withBuiltinSkills(args) {
  const given = args.some(
    (a) => a === "--builtin-skills-dir" || a.startsWith("--builtin-skills-dir="),
  );
  return given ? args : ["--builtin-skills-dir", BUILTIN_SKILLS, ...args];
}

function runExec(bin, args) {
  const child = spawn(bin, args, { stdio: "inherit" });
  child.on("error", (err) => {
    console.error(`error: failed to start ingenious exec: ${err.message}`);
    process.exit(1);
  });
  child.on("close", (code, signal) => {
    process.exit(signal ? 1 : (code ?? 0));
  });
  // The child stops its task on Ctrl-C and exits with its own code.
  for (const sig of ["SIGINT", "SIGTERM"]) {
    process.on(sig, () => child.kill(sig));
  }
}

function main() {
  const key = platformKey();
  const bin = PLATFORM_BINARIES[key];

  if (!bin) {
    console.error(`error: no prebuilt binary for platform '${key}'`);
    console.error("Supported: " + Object.keys(PLATFORM_BINARIES).join(", "));
    process.exit(1);
  }

  if (!fs.existsSync(bin)) {
    console.error(`error: binary not found at ${bin}`);
    console.error("The package may be incomplete or this platform binary is missing.");
    process.exit(1);
  }

  try {
    fs.accessSync(bin, fs.constants.X_OK);
  } catch {
    console.error(`error: binary at ${bin} is not executable`);
    process.exit(1);
  }

  // `ingenious exec "<task>"` runs one task without the web UI (PRD §6.1
  // Headless mode): its arguments go to the binary as they are, and its
  // exit code is the launcher's.
  if (process.argv[2] === "exec") {
    const [exec, ...rest] = process.argv.slice(2);
    runExec(bin, [exec, ...withBuiltinSkills(rest)]);
    return;
  }

  // `ingenious daemon` and `ingenious service` run the host in the
  // background (PRD 2.0 §5, §22): they answer and exit, and the host they
  // start serves this package's web UI with its skills.
  if (process.argv[2] === "daemon" || process.argv[2] === "service") {
    const args = process.argv.slice(2);
    const hasStaticDir = args.some(
      (a) => a === "--static-dir" || a.startsWith("--static-dir="),
    );
    const withUi = hasStaticDir || args.includes("--no-ui")
      ? args
      : [...args, "--static-dir", path.join(__dirname, "web")];
    const child = spawn(bin, withBuiltinSkills(withUi), {
      stdio: "inherit",
      env: {
        ...process.env,
        INGENIOUS_OFFICE_HELPER: path.join(__dirname, "office-to-pdf.mjs"),
        INGENIOUS_NODE: process.execPath,
      },
    });
    child.on("error", (err) => {
      console.error(`error: failed to start ingenious ${args[0]}: ${err.message}`);
      process.exit(1);
    });
    child.on("close", (code, signal) => process.exit(signal ? 1 : (code ?? 0)));
    return;
  }

  const { noOpen, serverArgs } = parseArgs(process.argv);

  // The built web UI bundle (apps/web/dist, from scripts/build-ui-web.sh)
  // ships inside this package as web/, next to the platform
  // binaries, not in the user's current directory. Pass its absolute path
  // so the server finds it regardless of where `npx` was run from, unless
  // the user already passed their own --static-dir (the server rejects
  // the flag twice).
  const staticDir = path.join(__dirname, "web");
  const hasStaticDir = serverArgs.some(
    (a) => a === "--static-dir" || a.startsWith("--static-dir="),
  );
  const args = withBuiltinSkills(
    hasStaticDir ? serverArgs : ["--static-dir", staticDir, ...serverArgs],
  );

  // Word and PowerPoint previews convert through a Node helper in this package.
  const server = spawn(bin, args, {
    stdio: ["inherit", "inherit", "pipe"],
    env: {
      ...process.env,
      INGENIOUS_OFFICE_HELPER: path.join(__dirname, "office-to-pdf.mjs"),
      INGENIOUS_NODE: process.execPath,
    },
  });

  let browserOpened = false;
  let stderrBuf = "";

  server.stderr.on("data", (chunk) => {
    const text = chunk.toString();
    process.stderr.write(text);

    if (!browserOpened) {
      stderrBuf += text;
      const match = SERVER_READY_RE.exec(stderrBuf);
      if (match) {
        browserOpened = true;
        const url = match[1];
        if (!noOpen) {
          openBrowser(url);
        }
        stderrBuf = "";
      } else if (stderrBuf.length > 4096) {
        // Prevent unbounded growth if the ready line never appears
        stderrBuf = stderrBuf.slice(-512);
      }
    }
  });

  server.on("error", (err) => {
    console.error(`error: failed to start server: ${err.message}`);
    process.exit(1);
  });

  server.on("close", (code, signal) => {
    if (signal) {
      process.exit(1);
    }
    process.exit(code ?? 0);
  });

  // Forward signals so Ctrl-C cleanly shuts down the child
  for (const sig of ["SIGINT", "SIGTERM"]) {
    process.on(sig, () => server.kill(sig));
  }
}

main();

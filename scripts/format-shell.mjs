#!/usr/bin/env node
// Formats the repository's shell scripts with shfmt (the WebAssembly build, so
// no Go toolchain is needed). The four-space indent matches the existing
// scripts.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { format } from "@wasm-fmt/shfmt";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const check = process.argv.includes("--check");
const options = { indent: 4 };

const files = [
  path.join(root, "run.sh"),
  ...fs
    .readdirSync(path.join(root, "scripts"))
    .filter((name) => name.endsWith(".sh"))
    .sort()
    .map((name) => path.join(root, "scripts", name)),
];

let dirty = 0;
for (const file of files) {
  const source = fs.readFileSync(file, "utf8");
  const formatted = format(source, path.relative(root, file), options);
  if (formatted === source) {
    continue;
  }
  dirty += 1;
  if (check) {
    console.error(`unformatted: ${path.relative(root, file)}`);
  } else {
    fs.writeFileSync(file, formatted);
    console.log(`formatted: ${path.relative(root, file)}`);
  }
}

if (dirty === 0) {
  console.log("shell scripts are formatted.");
} else if (check) {
  console.error(`${dirty} shell script(s) need formatting; run ./scripts/format.sh.`);
  process.exit(1);
}

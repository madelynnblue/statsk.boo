#!/usr/bin/env node
// Formats the Minijinja page templates with the same formatter VS Code's
// built-in HTML formatter uses. Prettier's HTML parser does not understand
// Jinja block tags and mangles them, so this is intentionally not Prettier.
//
// Keep these options in sync with .vscode/settings.json. The values match the
// VS Code defaults that produced the original formatted game page.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import htmlLanguageService from "vscode-html-languageservice";

const { getLanguageService, TextDocument } = htmlLanguageService;
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const templateDir = path.join(root, "templates");
const check = process.argv.includes("--check");

const options = {
  tabSize: 2,
  insertSpaces: true,
  wrapLineLength: 120,
  unformatted: "wbr",
  contentUnformatted: "pre,code,textarea",
  indentInnerHtml: false,
  wrapAttributes: "auto",
  preserveNewLines: true,
  indentHandlebars: false,
  endWithNewline: false,
  extraLiners: "head, body, /html",
  templating: false,
};

function applyEdits(text, document, edits) {
  const sorted = [...edits].sort(
    (a, b) => document.offsetAt(b.range.start) - document.offsetAt(a.range.start),
  );
  let result = text;
  for (const edit of sorted) {
    const start = document.offsetAt(edit.range.start);
    const end = document.offsetAt(edit.range.end);
    result = result.slice(0, start) + edit.newText + result.slice(end);
  }
  return result;
}

const service = getLanguageService({});
let dirty = 0;

for (const name of fs
  .readdirSync(templateDir)
  .filter((file) => file.endsWith(".html"))
  .sort()) {
  const file = path.join(templateDir, name);
  const source = fs.readFileSync(file, "utf8");
  const document = TextDocument.create(pathToFileURL(file).href, "html", 1, source);
  const formatted = applyEdits(source, document, service.format(document, undefined, options));
  if (formatted === source) {
    continue;
  }
  dirty += 1;
  if (check) {
    console.error(`unformatted: templates/${name}`);
  } else {
    fs.writeFileSync(file, formatted);
    console.log(`formatted: templates/${name}`);
  }
}

if (dirty === 0) {
  console.log("templates are formatted.");
} else if (check) {
  console.error(`${dirty} template(s) need formatting; run ./scripts/format.sh.`);
  process.exit(1);
}

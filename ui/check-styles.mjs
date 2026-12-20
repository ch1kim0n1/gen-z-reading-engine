// Runs before every build: text sizes and spacing in styles.css come from the tokens in tokens.css.
import { readFileSync } from "node:fs";

const css = readFileSync(new URL("./src/styles.css", import.meta.url), "utf8").replace(/\/\*[^]*?\*\//g, (c) => c.replace(/[^\n]/g, " "));
// Titles drawn on a generated cover scale with the cover, not with the page.
const drawn = /cover-title|cover-author|\.empty \.icon|\.cover(?![\w-])/;
const call = /\b(calc|max|min|clamp)\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)/g;
const bad = [];
for (const [, sel, body] of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
  if (sel.split(",").every((s) => drawn.test(s))) continue;
  for (const [, prop, value] of body.matchAll(/(?<![\w-])(font-size|font|gap|row-gap|column-gap|padding(?:-\w+)*|margin(?:-\w+)*):\s*([^;]+)/g)) {
    // Up to 3px is an optical nudge; calc() and 97px or more are layout, not spacing.
    const font = prop.startsWith("font");
    const raw = value.replace(font ? /\/\s*\d+px/g : call, "").match(/(?<![\w.-])-?[\d.]+(px|r?em)/g) ?? [];
    const px = raw.map((v) => Math.abs(parseFloat(v)) * (v.endsWith("em") ? 16 : 1));
    if (px.some((v) => font || (v > 3 && v <= 96))) bad.push(`${sel.trim().replace(/\s+/g, " ")} { ${prop}: ${value.trim()} }`);
  }
}
if (bad.length) {
  console.error(`Use a token from tokens.css for:\n${bad.join("\n")}`);
  process.exit(1);
}
console.log("styles ok");

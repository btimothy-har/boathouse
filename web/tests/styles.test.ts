import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

// Every size and distance hangs on a named value of `styles/look.css`, or the settings of a browser
// pass it by. This reads the other style files for one that does not.

/** A length that stays what it is whatever a browser chose. `em`, `%` and the like follow what does. */
const FIXED = /(?<![\w.-])-?(\d*\.)?\d+(rem|px|pt|pc|cm|mm|in|q)(?![\w-])/gi;
const NAMED = /^ \* var\(--(text-scale|room|control-room)\)/;
/** Lines, corners and shadows are not sizes. */
const SHAPE = /^(border|outline)(-|$)|^(box-shadow|clip-path)$/;
/** A hairline, and the box that hides something. */
const HAIR = /^-?1px$/;

/** The declarations of a style sheet that write a size or a distance out. */
function writtenOut(css: string): string[] {
  const found: string[] = [];
  const bare = css.replace(/\/\*[\s\S]*?\*\//g, "");
  for (const [, declaration = ""] of bare.matchAll(/([^{};]+)(?=[;}])/g)) {
    const colon = declaration.indexOf(":");
    if (colon < 0 || declaration.trim().startsWith("@")) continue;
    const property = declaration.slice(0, colon).trim();
    const value = declaration
      .slice(colon + 1)
      .replace(/\s+/g, " ")
      .trim();
    if (SHAPE.test(property)) continue;
    const fixed = [...value.matchAll(FIXED)].some(
      (length) =>
        Number.parseFloat(length[0]) !== 0 &&
        !HAIR.test(length[0]) &&
        !NAMED.test(value.slice(length.index + length[0].length)),
    );
    // The `font` shorthand can hide a height of a line that the spacing should set.
    const line = property === "font" && /\/ ?\d/.test(value);
    if (fixed || line) found.push(`${property}: ${value}`);
  }
  return found;
}

const src = fileURLToPath(new URL("../src/", import.meta.url));

describe("the style files", () => {
  it("write no size or distance outside the named values", () => {
    const files = readdirSync(src, { recursive: true, encoding: "utf8" }).filter(
      (file) => file.endsWith(".css") && !file.endsWith("look.css"),
    );
    expect(files.length).toBeGreaterThan(10);
    const found = files.flatMap((file) =>
      writtenOut(readFileSync(src + file, "utf8")).map((one) => `${file}: ${one}`),
    );
    expect(found, "hang each on a value of styles/look.css").toEqual([]);
  });

  it.each([
    "a { font-size: 0.875rem; }",
    "a { padding: calc(1rem * var(--room)) 1rem; }",
    "a { margin-top: -4px }",
    "a { width: min(100%, 26rem); }",
    "@media (max-width: 40rem) { a { height: 2rem; } }",
    "a { --gap: 0.5rem; }",
    "a { font:\n    calc(1rem * var(--text-scale)) / 1.4 serif; }",
    "a { gap: calc(1rem * var(--other)); }",
  ])("are told of %s", (css) => {
    expect(writtenOut(css)).toHaveLength(1);
  });

  it("are left alone with what hangs on a name, follows the text or is no size", () => {
    const css = `
      a { padding: calc(-0.75rem * var(--room)) 0 0.1em 15dvh; width: var(--list-width); }
      a:hover { border: 1px solid; border-radius: 0.5rem; box-shadow: 0 0.125rem 0.5rem red; }
      .hidden { width: 1px; bottom: env(safe-area-inset-bottom, 0px); }
    `;
    expect(writtenOut(css)).toEqual([]);
  });
});

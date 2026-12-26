// Puts the named values of `src/mock/look.css` into the styles as they are served, for the mock alone. What it
// touches is what would have to be written with a name to make this real, so it counts that too.
const REM = /(?<![\w.-])-?\d*\.?\d+rem/g;
const DISTANCE = /^(padding|margin|gap|row-gap|column-gap)(-|$)/;

const room = (value, name) => value.replace(REM, (rem) => `calc(${rem} * var(${name}))`);
const text = (rem) => `calc(${rem} * var(--text-scale))`;
// These hold words side by side, so they have to grow with the text.
const WIDTHS = {
  "4.75rem": "calc(4.75rem * var(--text-scale) + 1rem * (var(--room) - 1))",
  "17rem": "calc(17rem * (1 + (var(--text-scale) - 1) * 0.7))",
};

export function namedValues() {
  const counts = { sizes: 0, distances: 0, heights: 0, lines: 0, widths: 0 };
  const change = (declaration, value, kind) => {
    if (value === declaration.value) return;
    declaration.value = value;
    counts[kind] += 1;
  };
  const plugin = {
    postcssPlugin: "named-values",
    Once(root) {
      root.walkDecls((one) => {
        const { prop, value } = one;
        if (prop.startsWith("--")) return;
        if (prop === "font-size") change(one, value.replace(REM, text), "sizes");
        else if (prop === "font" && value.includes("rem")) {
          const named = value.replace(REM, text).replace("/ 1.47", "/ var(--line)");
          change(one, named, "sizes");
        } else if (prop === "line-height") {
          change(one, value.replace(REM, text), "lines");
        } else if (prop === "min-height") change(one, room(value, "--control-room"), "heights");
        else if (DISTANCE.test(prop)) change(one, room(value, "--room"), "distances");
        else if (prop === "grid-template") {
          const wide = value.replace(REM, (rem) => WIDTHS[rem] ?? rem);
          change(one, wide, "widths");
        }
      });
    },
  };
  return { plugin, counts };
}

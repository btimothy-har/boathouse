// How large the app is in this browser. A phone and a desktop want different values, so the server does
// not keep it. The values each step stands for are in `styles/look.css`.

export const LOOKS = {
  text: {
    label: "Text size",
    unset: "normal",
    steps: { small: "Small", normal: "Normal", large: "Large", larger: "Larger" },
  },
  spacing: {
    label: "Spacing",
    unset: "normal",
    steps: { tight: "Tight", normal: "Normal", roomy: "Roomy" },
  },
} as const;

export type LookName = keyof typeof LOOKS;

const storageKey = (name: LookName) => `hopper:${name}`;

/** The step this browser chose, or the one for a browser that chose nothing. */
export function chosenLook(name: LookName): string {
  try {
    const held = localStorage.getItem(storageKey(name));
    return held !== null && held in LOOKS[name].steps ? held : LOOKS[name].unset;
  } catch {
    return LOOKS[name].unset;
  }
}

/** Counts at once. A browser that refuses storage keeps it until the page is gone. */
export function chooseLook(name: LookName, step: string): void {
  document.documentElement.dataset[name] = step;
  try {
    localStorage.setItem(storageKey(name), step);
  } catch {
    // It stays as it is on this page.
  }
}

export function applyLook(): void {
  for (const name of Object.keys(LOOKS) as LookName[]) {
    document.documentElement.dataset[name] = chosenLook(name);
  }
}

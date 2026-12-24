import { build } from "vite";

/** Builds the app and the page with single components once, before any browser test. */
export default () => build({ mode: "pieces", logLevel: "warn" });

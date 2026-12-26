import { render } from "preact";
import { App } from "./App";
import { applyLook } from "./mock/Look";
import "./styles/index.css";

if (import.meta.env.VITE_MOCK) applyLook();
const root = document.getElementById("app");
if (root) render(<App />, root);

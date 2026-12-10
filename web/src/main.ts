import { mount } from "svelte";
import App from "./App.svelte";
import "./assets/app.css";
import "blobatar/motion.css";
import { applyStoredTheme } from "./lib/app/theme";

applyStoredTheme();
if (window.location.hash.startsWith("#mini")) document.getElementById("splash")?.remove();

document.addEventListener("contextmenu", (e) => e.preventDefault());

const app = mount(App, { target: document.getElementById("app")! });

export default app;

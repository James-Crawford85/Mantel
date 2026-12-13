import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { app } from "./lib/state.svelte";

const target = document.getElementById("app");
if (!target) throw new Error("Missing #app element");

// Development builds expose the app state for scripted checks (never in release builds).
if (import.meta.env.DEV) (window as unknown as { mantel: typeof app }).mantel = app;

export default mount(App, { target });

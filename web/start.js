// Loads the WebAssembly app. A file of its own: the Content Security Policy allows no inline script.
import init, { start } from "./pkg/noxen_tv.js";

init().then(start);

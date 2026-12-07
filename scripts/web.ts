// Serves dist/ on localhost and opens it in Chrome, to look at the TV app without a TV.
// Usage: bun scripts/web.ts [port]   (set NO_OPEN=1 to skip opening Chrome)
import { join, normalize } from "node:path";

const root = join(import.meta.dir, "..", "dist");
const port = Number(process.argv[2] ?? 5173);

const server = Bun.serve({
  port,
  async fetch(request) {
    const path = normalize(decodeURIComponent(new URL(request.url).pathname)).replace(/^(\.\.[/\\])+/, "");
    const file = Bun.file(join(root, path.endsWith("/") ? `${path}index.html` : path));
    if (!(await file.exists())) return new Response("Not found", { status: 404 });
    // Never cache: every reload shows the latest build.
    return new Response(file, { headers: { "Cache-Control": "no-store" } });
  },
});

const url = `http://localhost:${server.port}/`;
console.log(`Noxen TV app: ${url}  (Ctrl+C to stop)`);
if (!process.env.NO_OPEN) Bun.spawn(["open", "-a", "Google Chrome", url]);

// Serves dist-tv/ on localhost and opens it in Chrome, to look at the TV app without a TV.
// Usage: bun scripts/web.ts [port]   (set NO_OPEN=1 to skip opening Chrome)
import { join, normalize } from "node:path";

const root = join(import.meta.dir, "..", "dist-tv");
const port = Number(process.argv[2] ?? 5173);

const handler = async (request: Request) => {
  const path = normalize(decodeURIComponent(new URL(request.url).pathname)).replace(/^(\.\.[/\\])+/, "");
  const file = Bun.file(join(root, path.endsWith("/") ? `${path}index.html` : path));
  if (!(await file.exists())) return new Response("Not found", { status: 404 });
  // Never cache: every reload shows the latest build.
  return new Response(file, { headers: { "Cache-Control": "no-store" } });
};

// If the port is taken (an earlier run is still going), use the next free one.
function listen(start: number) {
  for (let candidate = start; candidate < start + 20; candidate++) {
    try {
      return Bun.serve({ port: candidate, fetch: handler });
    } catch {}
  }
  throw new Error(`no free port from ${start}`);
}

const server = listen(port);
const url = `http://localhost:${server.port}/`;
console.log(`Noxen TV app: ${url}  (Ctrl+C to stop)`);
if (!process.env.NO_OPEN) Bun.spawn(["open", "-a", "Google Chrome", url]);

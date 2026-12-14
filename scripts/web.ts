// Serves dist-tv/ on this Mac only and opens it in Chrome, to look at the TV app without a TV.
// Usage: bun scripts/web.ts [port]   (set NO_OPEN=1 to skip opening Chrome)
import { realpath } from "node:fs/promises";
import { join, sep } from "node:path";

/** Loopback only: the build carries the TMDB token, so nothing on the network may fetch it. */
export const HOSTNAME = "127.0.0.1";
const HOSTS = new Set(["127.0.0.1", "localhost"]);

/** The request handler for the files under `root`. */
export function handler(root: string) {
  return async (request: Request): Promise<Response> => {
    const url = new URL(request.url);
    // A website that points its own name at 127.0.0.1 keeps that name in `Host`.
    if (!HOSTS.has(url.hostname)) return new Response("Forbidden", { status: 403 });
    let path: string;
    try {
      path = decodeURIComponent(url.pathname);
    } catch {
      return new Response("Bad request", { status: 400 });
    }
    const parts = path.split("/");
    if (path.includes("\0") || path.includes("\\") || parts.some((part) => part === ".." || part.startsWith("."))) {
      return new Response("Bad request", { status: 400 });
    }
    const wanted = join(root, path.endsWith("/") ? `${path}index.html` : path);
    try {
      // Also follows links: nothing outside the folder is served.
      const [real, base] = await Promise.all([realpath(wanted), realpath(root)]);
      if (!real.startsWith(base + sep)) return new Response("Not found", { status: 404 });
      const file = Bun.file(real);
      if (!(await file.exists())) return new Response("Not found", { status: 404 });
      // Never cache: every reload shows the latest build.
      return new Response(file, { headers: { "Cache-Control": "no-store" } });
    } catch {
      return new Response("Not found", { status: 404 });
    }
  };
}

/** If the port is taken (an earlier run is still going), uses the next free one. */
export function listen(root: string, start: number) {
  for (let candidate = start; candidate < start + 20; candidate++) {
    try {
      return Bun.serve({ hostname: HOSTNAME, port: candidate, fetch: handler(root) });
    } catch {}
  }
  throw new Error(`no free port from ${start}`);
}

if (import.meta.main) {
  const server = listen(join(import.meta.dir, "..", "dist-tv"), Number(process.argv[2] ?? 5173));
  const url = `http://${HOSTNAME}:${server.port}/`;
  console.log(`Noxen TV app: ${url}  (Ctrl+C to stop)`);
  if (!process.env.NO_OPEN) Bun.spawn(["open", "-a", "Google Chrome", url]);
}

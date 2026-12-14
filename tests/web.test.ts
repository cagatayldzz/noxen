import { afterAll, beforeAll, expect, test } from "bun:test";
import { mkdtemp, rm, symlink, writeFile } from "node:fs/promises";
import { networkInterfaces, tmpdir } from "node:os";
import { join } from "node:path";
import { handler, listen } from "../scripts/web";

let dir: string;
beforeAll(async () => {
  dir = await mkdtemp(join(tmpdir(), "noxen-web-"));
  await Bun.write(join(dir, "root", "index.html"), "<html></html>");
  await writeFile(join(dir, "root", ".env"), "SECRET=1");
  await writeFile(join(dir, "secret.txt"), "outside");
  await symlink(join(dir, "secret.txt"), join(dir, "root", "link.txt"));
});
afterAll(() => rm(dir, { recursive: true, force: true }));

const status = async (url: string) => (await handler(join(dir, "root"))(new Request(url))).status;

test("serves the folder and nothing else", async () => {
  expect(await status("http://127.0.0.1/")).toBe(200);
  expect(await status("http://localhost/index.html")).toBe(200);
  expect(await status("http://127.0.0.1/missing")).toBe(404);
  expect(await status("http://127.0.0.1/link.txt")).toBe(404);
  expect(await status("http://127.0.0.1/.env")).toBe(400);
  expect(await status("http://127.0.0.1/..%2Fsecret.txt")).toBe(400);
});

test("malformed paths are controlled errors", async () => {
  for (const path of ["%", "%E0%A4%A", "%00", "a%5Cb"]) expect(await status(`http://127.0.0.1/${path}`)).toBe(400);
});

test("other host names are refused", async () => {
  expect(await status("http://attacker.example/")).toBe(403);
});

test("listens on loopback only", async () => {
  const server = listen(join(dir, "root"), 5391);
  try {
    expect(server.hostname).toBe("127.0.0.1");
    expect((await fetch(`http://127.0.0.1:${server.port}/`)).status).toBe(200);
    const lan = Object.values(networkInterfaces())
      .flat()
      .find((address) => address?.family === "IPv4" && !address.internal)?.address;
    if (lan) await expect(fetch(`http://${lan}:${server.port}/`, { signal: AbortSignal.timeout(2000) })).rejects.toThrow();
  } finally {
    server.stop(true);
  }
});

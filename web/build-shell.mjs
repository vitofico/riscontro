// Run after Vite has resolved and fingerprinted the production bundle.
import { readFile, writeFile, readdir, stat } from "node:fs/promises";
import { createHash } from "node:crypto";
import { join } from "node:path";

const root = new URL("./dist/", import.meta.url);
const read = (file) => readFile(new URL(file, root));
const html = (await read("index.html")).toString();
const manifest = JSON.parse(await read("app.webmanifest"));
const assets = (await readdir(new URL("assets/", root)))
  .filter((name) => /\.(css|js|woff2|svg|png)$/.test(name))
  .map((name) => join("assets", name).replaceAll("\\", "/"))
  .sort();
for (const [, path] of html.matchAll(/(?:src|href)="\/([^"]+)"/g)) {
  if (path.startsWith("assets/") && !assets.includes(path))
    throw new Error("Missing bundle asset " + path);
  await stat(new URL(path, root));
}
const optional = [
  "mark.svg",
  "app.webmanifest",
  ...manifest.icons.map((icon) => icon.src.slice(1)),
];
const worker = await read("sw.js");
const hash = createHash("sha256").update(worker);
for (const path of ["index.html", "offline.html", ...assets, ...optional]) {
  const bytes = await read(path);
  if (!bytes.length) throw new Error("Empty public file " + path);
  hash.update(path).update(bytes);
}
const shell = {
  version: "riscontro-shell-" + hash.digest("hex").slice(0, 20),
  required: [
    "/",
    "/offline.html",
    ...assets
      .filter((path) => /\.(css|js)$/.test(path))
      .map((path) => "/" + path),
  ],
  optional: [
    ...optional,
    ...assets.filter((path) => !/\.(css|js)$/.test(path)),
  ].map((path) => "/" + path),
};
await writeFile(
  new URL("sw.js", root),
  "const shell = " + JSON.stringify(shell) + ";\n" + worker,
);

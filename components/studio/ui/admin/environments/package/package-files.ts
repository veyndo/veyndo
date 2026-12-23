/** Finds the files of one business package in an archive or in a folder a person chose; everything else in a repository stays unread. */
import type { Entry } from "./zip";

const HEAD = "business.json",
  SIGNATURE = "signature.json";
const FOLDERS = [
  "apps",
  "flows",
  "models",
  "offers",
  "pages",
  "pools",
  "price-rules",
  "products",
  "promotions",
  "rules",
  "surfaces",
];
/** The most bytes a server reads as one package. */
const BYTES = 32 * 1024 * 1024;

export type Unreadable = "none" | "several" | "large" | "text";

/** The part of a path below `root` when the package can have such a file. */
function inside(path: string, root: string): string | undefined {
  if (!path.startsWith(root)) return undefined;
  const name = path.slice(root.length);
  const [folder, file, ...deeper] = name.split("/");
  if (file === undefined)
    return name === HEAD || name === SIGNATURE ? name : undefined;
  return FOLDERS.includes(folder ?? "") &&
    file &&
    !file.startsWith(".") &&
    !deeper.length
    ? name
    : undefined;
}

/** The files by their path inside the package, or why there is no single package. */
export async function packageFiles(
  entries: Entry[],
): Promise<Record<string, string> | Unreadable> {
  const depth = (path: string) => path.split("/").length;
  const heads = entries
    .map((entry) => entry.path)
    .filter((path) => path === HEAD || path.endsWith(`/${HEAD}`))
    .sort((a, b) => depth(a) - depth(b));
  const [head, next] = heads;
  if (head === undefined) return "none";
  if (next !== undefined && depth(next) === depth(head)) return "several";
  const root = head.slice(0, -HEAD.length);
  const own = entries.flatMap((entry) => {
    const name = inside(entry.path, root);
    return name === undefined ? [] : [{ name, entry }];
  });
  if (own.reduce((sum, { entry }) => sum + entry.size, 0) > BYTES)
    return "large";
  try {
    return Object.fromEntries(
      await Promise.all(
        own.map(async ({ name, entry }) => [name, await entry.text()]),
      ),
    );
  } catch {
    return "text";
  }
}

/** The files of a folder a person chose in the browser. */
export const chosenFiles = (list: FileList): Entry[] =>
  [...list].map((file) => ({
    path: file.webkitRelativePath || file.name,
    size: file.size,
    text: async () =>
      new TextDecoder("utf-8", { fatal: true }).decode(
        await file.arrayBuffer(),
      ),
  }));

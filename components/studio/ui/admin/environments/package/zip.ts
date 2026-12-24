/** ZIP archives without compression, so a browser can save and read the files of a package without a library. Compressed ones are read too. */

const LOCAL = 0x04034b50,
  CENTRAL = 0x02014b50,
  END = 0x06054b50;
/** Names are UTF-8. */
const UTF8 = 0x0800;
/** 1 January 1980, the first day the format knows: the same files give the same archive. */
const DAY = 0x21;

const table = Array.from({ length: 256 }, (_, at) => {
  let sum = at;
  for (let bit = 0; bit < 8; bit++)
    sum = sum & 1 ? (sum >>> 1) ^ 0xedb88320 : sum >>> 1;
  return sum >>> 0;
});
function checksum(bytes: Uint8Array): number {
  let sum = 0xffffffff;
  for (const byte of bytes) sum = (sum >>> 8) ^ table[(sum ^ byte) & 255]!;
  return (sum ^ 0xffffffff) >>> 0;
}

/** Fields of two and four bytes, one after the other. */
function record(...fields: [size: 2 | 4, value: number][]): Uint8Array {
  const view = new DataView(
    new ArrayBuffer(fields.reduce((sum, [size]) => sum + size, 0)),
  );
  let at = 0;
  for (const [size, value] of fields) {
    if (size === 2) view.setUint16(at, value, true);
    else view.setUint32(at, value, true);
    at += size;
  }
  return new Uint8Array(view.buffer);
}

export function zip(files: Record<string, string>): Blob {
  const parts: Uint8Array[] = [],
    directory: Uint8Array[] = [];
  const encoder = new TextEncoder();
  let at = 0;
  const names = Object.keys(files).sort();
  for (const path of names) {
    const name = encoder.encode(path),
      content = encoder.encode(files[path]);
    const shared: [2 | 4, number][] = [
      [2, 20],
      [2, UTF8],
      [2, 0],
      [2, 0],
      [2, DAY],
      [4, checksum(content)],
      [4, content.length],
      [4, content.length],
      [2, name.length],
      [2, 0],
    ];
    const head = record([4, LOCAL], ...shared);
    directory.push(
      record(
        [4, CENTRAL],
        [2, 20],
        ...shared,
        [2, 0],
        [2, 0],
        [2, 0],
        [4, 0],
        [4, at],
      ),
      name,
    );
    parts.push(head, name, content);
    at += head.length + name.length + content.length;
  }
  const size = directory.reduce((sum, part) => sum + part.length, 0);
  const end = record(
    [4, END],
    [2, 0],
    [2, 0],
    [2, names.length],
    [2, names.length],
    [4, size],
    [4, at],
    [2, 0],
  );
  return new Blob([...parts, ...directory, end] as BlobPart[], {
    type: "application/zip",
  });
}

export type Entry = {
  path: string;
  size: number;
  /** The content; fails when it is longer than the archive states. */
  text: () => Promise<string>;
};

/** The files of an archive; `null` for anything else. */
export async function unzip(archive: Blob): Promise<Entry[] | null> {
  const bytes = new Uint8Array(await archive.arrayBuffer());
  const view = new DataView(bytes.buffer);
  let end = bytes.length - 22;
  while (end >= 0 && view.getUint32(end, true) !== END) end--;
  if (end < 0) return null;
  const entries: Entry[] = [];
  let at = view.getUint32(end + 16, true);
  try {
    for (let left = view.getUint16(end + 10, true); left > 0; left--) {
      if (view.getUint32(at, true) !== CENTRAL) return null;
      const method = view.getUint16(at + 10, true),
        packed = view.getUint32(at + 20, true),
        size = view.getUint32(at + 24, true),
        length = view.getUint16(at + 28, true),
        more = view.getUint16(at + 30, true) + view.getUint16(at + 32, true),
        start = view.getUint32(at + 42, true);
      const path = new TextDecoder().decode(
        bytes.subarray(at + 46, at + 46 + length),
      );
      const from =
        start +
        30 +
        view.getUint16(start + 26, true) +
        view.getUint16(start + 28, true);
      const content = bytes.subarray(from, from + packed);
      if (!path.endsWith("/"))
        entries.push({
          path,
          size,
          text: async () =>
            new TextDecoder("utf-8", { fatal: true }).decode(
              method === 0 ? content : await inflate(content, size),
            ),
        });
      at += 46 + length + more;
    }
  } catch (error) {
    if (error instanceof RangeError) return null;
    throw error;
  }
  return entries;
}

async function inflate(content: Uint8Array, size: number): Promise<Uint8Array> {
  const reader = new Response(content as BodyInit)
    .body!.pipeThrough(new DecompressionStream("deflate-raw"))
    .getReader();
  const whole = new Uint8Array(size);
  let at = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) return whole.subarray(0, at);
    if (at + value.length > size) {
      await reader.cancel();
      throw new RangeError("The archive states another size");
    }
    whole.set(value, at);
    at += value.length;
  }
}

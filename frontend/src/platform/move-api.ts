/** Takes the archive of a shop in: announces it with its first line, sends the pieces that are still missing and starts the check. */
import { browserRequest } from "../shared/api/browser-session";
import type { LockedCopy } from "../shared/i18n/move-i18n";
import { PlatformError, platformRequest } from "./platform-api";

export type PlatformMove = {
  shop: string;
  id: string;
  direction: "in" | "out";
  state: string;
  name: string | null;
  digest: string | null;
  error: string | null;
  createdAt: string;
  arrivalCode: string | null;
  owed: Record<string, number> | null;
} & LockedCopy;
export type PlatformMoves = { targetKey: string; moves: PlatformMove[] };

/** The first line of an archive names its format and keys; it is far shorter than this. */
const FIRST_LINE = 4096;

/** The first line of the file, or nothing when it is not an archive of a shop. */
export async function firstLine(file: Blob): Promise<string | undefined> {
  const [line, rest] = (await file.slice(0, FIRST_LINE).text()).split("\n", 2);
  return rest !== undefined && line.startsWith("{") ? line : undefined;
}

type Announced = {
  shop: string;
  id: string;
  state: string;
  pieceSize: number;
  pieces: number | null;
};

/** Sends an archive. Pieces that are already here are not sent again. */
export async function sendArchive(
  token: string,
  archive: { file: Blob; header: string; digest: string; ownerEmail: string },
  onProgress: (done: number, all: number) => void,
) {
  const { file, header, digest, ownerEmail } = archive;
  const move = await platformRequest<Announced>(
    token,
    "/api/platform/shop-moves",
    { header, size: file.size, digest, ownerEmail },
  );
  if (move.state !== "receiving") return;
  const at = `/api/platform/shop-moves/${encodeURIComponent(move.shop)}/${encodeURIComponent(move.id)}`;
  const all = Math.ceil(file.size / move.pieceSize);
  for (let seq = move.pieces ?? 0; seq < all; seq++) {
    onProgress(seq, all);
    const path = `${at}/pieces/${seq}`;
    const answer = await fetch(
      path,
      browserRequest(path, {
        method: "PUT",
        headers: {
          "content-type": "application/octet-stream",
          ...(token ? { Authorization: `Bearer ${token}` } : {}),
        },
        body: file.slice(seq * move.pieceSize, (seq + 1) * move.pieceSize),
      }),
    );
    if (!answer.ok) {
      const said = (await answer.json().catch(() => undefined)) as
        { errors?: { detail?: string }[] } | undefined;
      throw new PlatformError(answer.status, said?.errors?.[0]?.detail ?? "");
    }
  }
  onProgress(all, all);
  await platformRequest(
    token,
    `/api/platform/shop-moves/${encodeURIComponent(move.shop)}/${encodeURIComponent(move.id)}/check`,
    {},
  );
}

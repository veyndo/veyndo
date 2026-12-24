/** Reads the published page documents a visitor of the channel may see; the shop filters them by status and rights. */
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import { normalizePage, type Page } from "../model";

export async function readPublishedPages(
  request: RequestFn,
  options?: Parameters<RequestFn>[3],
): Promise<Page[]> {
  const rows: Page[] = [];
  let after: string | undefined;
  do {
    const value = await request(
      "/store-api/apps/site_builder/actions/pages",
      { limit: 100, ...(after ? { after } : {}) },
      "POST",
      options,
    );
    rows.push(...(value.elements ?? []).map(normalizePage));
    after = value.nextCursor ?? undefined;
  } while (after);
  return rows;
}

/** Pure import-centre rules: parsing a JSON or NDJSON file into product rows, chunk offsets for upload and resume, unfinished states and the CSV of rejected rows. */
export type ImportState =
  | "uploading"
  | "validating"
  | "prepared"
  | "publishing"
  | "published"
  | "failed"
  | "cancelled";
export type ImportJob = {
  id: string;
  state: ImportState;
  source: string | null;
  rows: { total: number; valid: number; invalid: number; published: number };
  error: string | null;
  createdAt: string;
  updatedAt: string;
  finishedAt: string | null;
  approvedBy: string | null;
};
export type ImportList = {
  elements: ImportJob[];
  rowLimit: number;
  uploadChunk: number;
};
export type RejectedRow = {
  row: number;
  productId: string | null;
  productNumber: string | null;
  errors: unknown;
};

/** States in which the worker still advances the job and the view polls. */
export const running: ImportState[] = ["validating", "publishing"];
/** States the merchant can still cancel. */
export const open: ImportState[] = [
  "uploading",
  "validating",
  "prepared",
  "publishing",
];

/** Product rows of a JSON array or of one JSON object per line; the error names the 1-based line. */
export function parseRows(
  text: string,
): { rows: Record<string, unknown>[] } | { line: number } {
  const trimmed = text.trim();
  if (!trimmed) return { line: 1 };
  if (trimmed.startsWith("[")) {
    try {
      const value: unknown = JSON.parse(trimmed);
      if (!Array.isArray(value)) return { line: 1 };
      const bad = value.findIndex(
        (v) => !v || typeof v !== "object" || Array.isArray(v),
      );
      return bad >= 0 ? { line: bad + 1 } : { rows: value };
    } catch {
      return { line: 1 };
    }
  }
  const rows: Record<string, unknown>[] = [];
  const lines = text.split(/\r?\n/);
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i].trim();
    if (!line) continue;
    try {
      const value: unknown = JSON.parse(line);
      if (!value || typeof value !== "object" || Array.isArray(value))
        return { line: i + 1 };
      rows.push(value as Record<string, unknown>);
    } catch {
      return { line: i + 1 };
    }
  }
  return rows.length ? { rows } : { line: 1 };
}

/** The offsets of the chunks still to upload, starting after the rows the server already holds. */
export function chunkOffsets(total: number, uploaded: number, chunk: number) {
  const out: number[] = [];
  for (let at = Math.max(0, uploaded); at < total; at += chunk) out.push(at);
  return out;
}

/** The share of the job's work that is done, 0..1, for its current state. */
export function progressOf(job: ImportJob): number {
  const r = job.rows;
  if (job.state === "published") return 1;
  if (job.state === "publishing")
    return r.valid ? Math.min(1, r.published / r.valid) : 0;
  if (job.state === "validating")
    return r.total ? Math.min(1, (r.valid + r.invalid) / r.total) : 0;
  if (job.state === "prepared") return 1;
  return 0;
}

const cell = (v: unknown) => {
  const s =
    v === null || v === undefined
      ? ""
      : typeof v === "string"
        ? v
        : JSON.stringify(v);
  const safe = /^[=+\-@\t\r]/.test(s) ? `'${s}` : s;
  return /[",\n\r;]/.test(safe) ? `"${safe.replaceAll('"', '""')}"` : safe;
};
/** Rejected rows as CSV (row, productId, productNumber, errors); formula prefixes are neutralised. */
export function rejectedCsv(rows: RejectedRow[]): string {
  return [
    "row,productId,productNumber,errors",
    ...rows.map((r) =>
      [r.row + 1, r.productId, r.productNumber, r.errors].map(cell).join(","),
    ),
  ].join("\n");
}

/** The error messages of one rejected row as short text. */
export function errorText(errors: unknown): string {
  if (Array.isArray(errors))
    return errors
      .map((e) =>
        typeof e === "string"
          ? e
          : e && typeof e === "object" && "detail" in e
            ? String((e as { detail: unknown }).detail)
            : JSON.stringify(e),
      )
      .join("; ");
  return typeof errors === "string" ? errors : JSON.stringify(errors);
}

/** The shop's page image library in the designer: list, and uploads checked in the browser before the server checks them again. */
import { useCallback, useEffect, useState } from "react";
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import { pageMediaLimit, pageMediaTypes, type PageImage } from "../site-media";

export type UploadProblem = "type" | "size" | "failed";
/** Whether a dropped or chosen file can become a page image. */
export function admissible(file: File): UploadProblem | undefined {
  if (!pageMediaTypes.includes(file.type)) return "type";
  if (file.size < 1 || file.size > pageMediaLimit) return "size";
  return undefined;
}
/** Uploads one image outside the library panel (for example a file dropped onto a section). */
export async function uploadPageImage(
  request: RequestFn,
  file: File,
): Promise<PageImage | { problem: UploadProblem }> {
  const problem = admissible(file);
  if (problem) return { problem };
  try {
    const body = new FormData();
    body.set("file", file);
    return (await request("/api/merchant/site/media", body)) as PageImage;
  } catch {
    return { problem: "failed" };
  }
}
export default function usePageMedia(request?: RequestFn) {
  const [images, setImages] = useState<PageImage[]>([]),
    [busy, setBusy] = useState(false);
  const refresh = useCallback(async () => {
    if (!request) return;
    try {
      const value = await request("/api/merchant/site/media");
      setImages(value?.elements ?? []);
    } catch {
      setImages([]);
    }
  }, [request]);
  useEffect(() => {
    void refresh();
  }, [refresh]);
  /** Uploads one image; resolves to the stored image or the reason it was refused. */
  const upload = async (
    file: File,
  ): Promise<PageImage | { problem: UploadProblem }> => {
    const problem = admissible(file);
    if (problem || !request) return { problem: problem ?? "failed" };
    setBusy(true);
    try {
      const body = new FormData();
      body.set("file", file);
      const image = (await request(
        "/api/merchant/site/media",
        body,
      )) as PageImage;
      setImages((all) => [image, ...all.filter((i) => i.id !== image.id)]);
      return image;
    } catch {
      return { problem: "failed" };
    } finally {
      setBusy(false);
    }
  };
  return { images, busy, upload, refresh };
}

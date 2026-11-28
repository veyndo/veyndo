/** Page images uploaded in the designer: their stored address is shop-independent, and the renderer adds the shop it is drawn in (the private sandbox in Studio, the live shop in the storefront). */
import { createContext, useContext } from "react";

export const pageMediaPrefix = "/store-api/site-media/";
/** The shop page images load from; unset leaves the address unchanged. */
export const MediaScope = createContext<string | undefined>(undefined);
export const useMediaScope = () => useContext(MediaScope);
/** The image address to draw: page images get `?shop=`, everything else is unchanged. */
export function mediaSrc(url: string, scope?: string) {
  if (!scope || !url.startsWith(pageMediaPrefix) || url.includes("?")) return url;
  return `${url}?shop=${encodeURIComponent(scope)}`;
}
export const pageMediaTypes = ["image/png", "image/jpeg", "image/webp"];
export const pageMediaLimit = 8 * 1024 * 1024;
/** Uploaded page image as the library lists it. */
export type PageImage = { id: string; url: string; filename: string; bytes: number };

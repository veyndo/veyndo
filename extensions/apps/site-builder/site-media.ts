/** Page images uploaded in the designer: their stored address is shop-independent, and the renderer adds the shop it is drawn in (the live shop in the storefront) or a private copy (the sandbox in Studio). */
import { createContext, useContext } from "react";

export const pageMediaPrefix = "/store-api/site-media/";
/** The company logo's public address; it names its shop and channel itself. */
export const companyLogoPrefix = "/store-api/company-logo/";
/** Where page images load from: the shop for public `?shop=` addresses, or a resolver for private (sandbox) images. */
export type MediaSource = {
  shop?: string;
  /** A loaded private copy (for example a blob URL); undefined falls back to the shop address. */
  resolve?: (url: string) => string | undefined;
};
export const MediaScope = createContext<MediaSource>({});
export const useMediaScope = () => useContext(MediaScope);
/** The image address to draw: page images get their private copy or `?shop=`, everything else is unchanged. */
export function mediaSrc(url: string, source: MediaSource = {}) {
  if (!url.startsWith(pageMediaPrefix) || url.includes("?")) return url;
  const own = source.resolve?.(url);
  if (own !== undefined) return own;
  return source.shop ? `${url}?shop=${encodeURIComponent(source.shop)}` : url;
}
export const pageMediaTypes = ["image/png", "image/jpeg", "image/webp"];
export const pageMediaLimit = 8 * 1024 * 1024;
/** Uploaded page image as the library lists it. */
export type PageImage = {
  id: string;
  url: string;
  filename: string;
  bytes: number;
};

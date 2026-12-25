/** Page images and the company logo of a sandbox are private: an <img> cannot carry the Studio credential, so the designer loads each one with an authenticated request and draws a blob copy. */
import { useEffect, useMemo, useRef, useState } from "react";
import {
  browserCredential,
  browserRequest,
} from "../../../../frontend/src/shared/api/browser-session";
import {
  companyLogoPrefix,
  pageMediaPrefix,
  type MediaSource,
} from "../site-media";

/** A transparent pixel while an image loads, so no broken-image icon flashes. */
const loading =
  "data:image/gif;base64,R0lGODlhAQABAAAAACH5BAEKAAEALAAAAAABAAEAAAICTAEAOw==";

export default function usePrivateMedia(shop: string): MediaSource {
  const [copies, setCopies] = useState<Record<string, string>>({});
  const asked = useRef(new Set<string>());
  const [wanted, setWanted] = useState<string[]>([]);
  // A different shop (another sandbox) starts over; old copies are released.
  useEffect(() => {
    asked.current = new Set();
    setWanted([]);
    return () =>
      setCopies((old) => {
        Object.values(old).forEach((u) => URL.revokeObjectURL(u));
        return {};
      });
  }, [shop]);
  useEffect(() => {
    let active = true;
    for (const url of wanted) {
      if (copies[url]) continue;
      // A page image belongs to the shop the request names; a logo's address carries shop and channel.
      const path = url.startsWith(companyLogoPrefix) ? url : url.split("?")[0];
      void fetch(
        path,
        browserRequest(path, {
          headers: {
            authorization: `Bearer ${browserCredential()}`,
            "x-tenant": shop,
          },
        }),
      )
        .then((r) => (r.ok ? r.blob() : Promise.reject(r.status)))
        .then((blob) => {
          if (active)
            setCopies((old) => ({ ...old, [url]: URL.createObjectURL(blob) }));
        })
        .catch(() => {});
    }
    return () => {
      active = false;
    };
  }, [wanted, shop]);
  return useMemo(
    () => ({
      shop,
      resolve: (url: string) => {
        if (
          !url.startsWith(pageMediaPrefix) &&
          !url.startsWith(companyLogoPrefix)
        )
          return undefined;
        if (copies[url]) return copies[url];
        if (!asked.current.has(url)) {
          asked.current.add(url);
          // Rendering must not set state; the request starts right after this render.
          queueMicrotask(() => setWanted((list) => [...list, url]));
        }
        return loading;
      },
    }),
    [shop, copies],
  );
}

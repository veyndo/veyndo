/** A surface staff works with, such as the counter or the task list, in the page document the shop published for its channel. Until the pages are read, and where the page designer is not installed, the built-in controls stand alone. */
import type { ReactNode } from "react";
import { useQuery } from "../../../../frontend/src/kit/query";
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import type { CommerceLayout } from "../commerce-layout";
import type { SiteProduct } from "../Renderer";
import { readPublishedPages } from "./published-pages";
import SurfaceLayout from "./SurfaceLayout";

export default function StudioSurface({
  kind,
  sections,
  request,
  workspace,
  channel,
  language,
  products = [],
  onAdd,
}: {
  kind: CommerceLayout;
  sections: Record<string, ReactNode>;
  request: RequestFn;
  workspace: string;
  channel: string;
  language: string;
  products?: SiteProduct[];
  onAdd?: (id: string, quantity?: number) => void;
}) {
  const options = { salesChannel: channel, locale: language };
  const site = useQuery(
    ["studio-surface", workspace, channel, language],
    async () => {
      const shop = (await request(
        "/store-api/apps/surfaces",
        undefined,
        "GET",
        options,
      )) as { publicApps?: string[]; mainLocale?: string };
      return {
        mainLocale: shop.mainLocale ?? language,
        pages: shop.publicApps?.includes("site_builder")
          ? await readPublishedPages(request, options)
          : [],
      };
    },
    { staleMs: 60_000 },
  );
  return (
    <SurfaceLayout
      kind={kind}
      sections={sections}
      language={language}
      host={
        site.data && {
          ...site.data,
          channel,
          products,
          request: (path, body, method, own) =>
            request(path, body, method, { ...options, ...own }),
          onAdd,
        }
      }
    />
  );
}

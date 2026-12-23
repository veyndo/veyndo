/** Render a surface as its published page document: the built-in controls of its owner and the parts of the document. Without a document the controls come first and the surface's starting parts follow. */
import { Fragment, type ReactNode } from "react";
import { getContentLocale } from "../../../../frontend/src/shared/api/shop-api";
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import {
  isSurface,
  type SurfacePart,
} from "../../../../frontend/src/shared/commerce/surfaces";
import { inheritedTheme, explicitTheme, type Page } from "../model";
import { commercePage, type CommerceLayout as Kind } from "../commerce-layout";
import SiteRenderer, { type SiteProduct } from "../Renderer";
import OfferPart from "../OfferPart";

export type SurfaceHost = {
  pages: Page[];
  channel: string;
  products: SiteProduct[];
  request: RequestFn;
  mainLocale: string;
  onProduct?: (id: string) => void;
  onAdd?: (id: string, quantity?: number) => void;
};

export default function SurfaceLayout({
  kind,
  sections,
  parts = [],
  host,
  language = getContentLocale(),
}: {
  kind: Kind;
  sections: Record<string, ReactNode>;
  /** What the surface shows besides its controls until the shop designs it. */
  parts?: SurfacePart[];
  host?: SurfaceHost;
  language?: string;
}) {
  const page = host && commercePage(host.pages, host.channel, kind);
  if (!host || !page) {
    const all = (
      <>
        {Object.entries(sections).map(([id, section]) => (
          <Fragment key={id}>{section}</Fragment>
        ))}
        {parts.map((part) => (
          <OfferPart
            key={JSON.stringify(part)}
            id={part.id}
            config={part.config}
            language={language}
            products={[]}
          />
        ))}
      </>
    );
    // The pages of the catalogue bring their own arrangement.
    return isSurface(kind) ? <div className="vy-sf-surface">{all}</div> : all;
  }
  return (
    <SiteRenderer
      page={page}
      products={host.products}
      theme={{
        ...inheritedTheme(host.pages, host.channel),
        ...explicitTheme(page.theme),
      }}
      language={language}
      mainLocale={host.mainLocale}
      channel={host.channel}
      request={host.request}
      nativeSections={sections}
      onProduct={host.onProduct}
      onAdd={host.onAdd}
    />
  );
}

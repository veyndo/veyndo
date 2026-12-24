/** The top of a page as a small desktop picture. It is drawn in a frame of its own: the rules of the designer around it never reach the page, and its sections keep the layout of a desktop screen. */
import { useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import SiteRenderer, { themeStyle, type SiteProduct } from "../Renderer";
import type { Page, Theme } from "../model";
import { useDesignText } from "./design-i18n";
import {
  frameSource,
  prepareFrame,
  screens,
  screenStyle,
} from "./preview-frame";

const { width } = screens.desktop;
/** Height of the picture in the panel, in pixels. */
const HEIGHT = 220;

export default function PageMiniature({
  page,
  theme,
  products,
  language,
  mainLocale,
  request = async () => ({}),
}: {
  page: Page;
  theme: Theme;
  products: SiteProduct[];
  language: string;
  mainLocale: string;
  request?: RequestFn;
}) {
  const t = useDesignText(),
    box = useRef<HTMLDivElement>(null),
    frame = useRef<HTMLIFrameElement>(null);
  const [mount, setMount] = useState<HTMLElement>(),
    [scale, setScale] = useState(0.15);
  const appearance = { ...theme, ...page.theme };
  useLayoutEffect(() => {
    const resize = () => {
      if (box.current?.clientWidth) setScale(box.current.clientWidth / width);
    };
    resize();
    const observer = new ResizeObserver(resize);
    if (box.current) observer.observe(box.current);
    return () => observer.disconnect();
  }, []);
  return (
    <div
      ref={box}
      className="designer-page-miniature"
      style={{ height: HEIGHT }}
      aria-hidden="true"
    >
      <iframe
        ref={frame}
        inert
        tabIndex={-1}
        title={t("preview")}
        sandbox="allow-same-origin"
        srcDoc={frameSource}
        onLoad={() => setMount(prepareFrame(frame.current, language, ""))}
        style={{ width, height: HEIGHT / scale, transform: `scale(${scale})` }}
      />
      {mount &&
        createPortal(
          <div
            className="shop"
            data-designed="true"
            style={{ ...themeStyle(appearance), ...screenStyle("desktop") }}
          >
            <SiteRenderer
              page={page}
              products={products}
              theme={appearance}
              language={language}
              mainLocale={mainLocale}
              request={request}
              channel={page.channel}
            />
          </div>,
          mount,
        )}
    </div>
  );
}

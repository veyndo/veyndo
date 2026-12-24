/** Renders one placed cinematic element from its validated configuration: lazy media with reserved space (no layout shift), posters for video, real products only, and motion that the scene runtime drives or the shop's intensity switches off. */
import {
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type MouseEvent,
} from "react";
import { contentText } from "../../../../frontend/src/shared/i18n/content-language";
import { motionAllowed } from "../../../../frontend/src/kit/tokens";
import { mediaImage } from "../../../../frontend/src/shared/media/product-media";
import { linkHref } from "../section-style";
import { mediaSrc, useMediaScope } from "../site-media";
import type { SiteLink } from "../model";
import type { SiteProduct } from "../Renderer";
import { parseCinematic } from "./elements";
import AppElement from "../AppElement";
import { useCinematicText } from "./cinematic-i18n";

type Text = Record<string, string>;
type Props = {
  id: string;
  config: Record<string, unknown>;
  products: SiteProduct[];
  language: string;
  mainLocale: string;
  /** Sales channel app elements on the stage render for. */
  channel: string;
  /** Studio preview: links select instead of navigating, video does not autoplay. */
  preview: boolean;
  onProduct?: (id: string) => void;
  onAdd?: (id: string, quantity?: number) => void;
};

/** Time left until `end`, split for display; null once it passed. */
export function remaining(end: string, now: number) {
  const ms = Date.parse(end) - now;
  if (!Number.isFinite(ms) || ms <= 0) return null;
  const s = Math.floor(ms / 1000);
  return {
    days: Math.floor(s / 86400),
    hours: Math.floor((s % 86400) / 3600),
    minutes: Math.floor((s % 3600) / 60),
    seconds: s % 60,
  };
}

export default function CinematicElement(props: Props) {
  const parsed = parseCinematic(props.id, props.config);
  const scope = useMediaScope();
  const w = useCinematicText();
  const t = (map?: unknown) =>
    contentText((map ?? {}) as Text, props.language, props.mainLocale);
  const img = (src: string) => mediaSrc(src, scope);
  if (!parsed.ok) return null;
  const c = parsed.config as Record<string, any>;
  const go = (link: SiteLink) => (e: MouseEvent) => {
    if (props.preview) {
      e.preventDefault();
      return;
    }
    if (link.kind === "product" && props.onProduct) {
      e.preventDefault();
      props.onProduct(link.target);
    }
  };
  const Button = ({
    link,
    className = "cine-cta",
  }: {
    link?: SiteLink;
    className?: string;
  }) =>
    link ? (
      <a className={className} href={linkHref(link)} onClick={go(link)}>
        {t(link.label) ||
          (link.kind === "product"
            ? props.products.find((p) => p.id === link.target)?.name
            : "") ||
          "→"}
      </a>
    ) : null;
  const product = (id: string) => props.products.find((p) => p.id === id);
  switch (props.id) {
    case "cinema-hero":
      return (
        <div
          className={`cine-hero is-${c.height} is-align-${c.align}`}
          style={{ "--cine-overlay": c.overlay / 100 } as CSSProperties}
        >
          {c.video ? (
            <HeroVideo
              src={c.video}
              poster={c.poster ? img(c.poster) : undefined}
              preview={props.preview}
            />
          ) : (
            c.image && (
              <img
                className="cine-cover"
                src={img(c.image)}
                alt=""
                fetchPriority="high"
                decoding="async"
              />
            )
          )}
          <div className="cine-hero-text" data-vy-reveal="">
            <h2>{t(c.headline)}</h2>
            {c.subline && <p>{t(c.subline)}</p>}
            <Button link={c.cta} />
          </div>
        </div>
      );
    case "cinema-scroll-story":
      return (
        <div
          className={`cine-story is-${c.side}`}
          data-cine=""
          data-cine-steps={c.steps.length}
          data-cine-step="0"
        >
          <div className="cine-story-media" aria-hidden="true">
            {c.steps.map((s: any, i: number) =>
              s.image ? (
                <img
                  key={i}
                  data-step={i}
                  src={img(s.image)}
                  alt=""
                  loading="lazy"
                  decoding="async"
                />
              ) : null,
            )}
          </div>
          <ol className="cine-story-steps">
            {c.steps.map((s: any, i: number) => (
              <li
                key={i}
                data-step={i}
                aria-label={w("stepOf", { n: i + 1, count: c.steps.length })}
              >
                <h3>{t(s.title)}</h3>
                {s.body && <p>{t(s.body)}</p>}
              </li>
            ))}
          </ol>
        </div>
      );
    case "cinema-parallax":
      return (
        <div className="cine-parallax" data-cine="">
          {c.layers.map((l: any, i: number) => (
            <img
              key={i}
              className="cine-layer"
              src={img(l.image)}
              alt=""
              loading="lazy"
              decoding="async"
              style={{ "--cine-depth": l.depth } as CSSProperties}
            />
          ))}
          {c.headline && (
            <h2 className="cine-parallax-title">{t(c.headline)}</h2>
          )}
        </div>
      );
    case "cinema-text-reveal": {
      const value = t(c.text);
      const parts = c.unit === "line" ? value.split(/\n+/) : value.split(/\s+/);
      return (
        <p
          className={`cine-reveal is-${c.size} is-${c.unit}`}
          data-cine=""
          aria-label={value}
        >
          {parts.map((part: string, i: number) => (
            <span
              key={i}
              aria-hidden="true"
              style={
                { "--cine-i": i, "--cine-n": parts.length } as CSSProperties
              }
            >
              {part}
              {c.unit === "word" ? " " : ""}
            </span>
          ))}
        </p>
      );
    }
    case "cinema-sequence":
      return (
        <figure
          className="cine-sequence"
          data-cine=""
          data-cine-steps={c.frames.length}
          data-cine-step="0"
        >
          <div className="cine-frames">
            {c.frames.map((f: string, i: number) => (
              <img
                key={i}
                data-step={i}
                src={img(f)}
                alt=""
                loading={i ? "lazy" : "eager"}
                decoding="async"
              />
            ))}
          </div>
          {c.caption && <figcaption>{t(c.caption)}</figcaption>}
        </figure>
      );
    case "cinema-lookbook":
      return (
        <figure className="cine-lookbook">
          <img
            className="cine-cover"
            src={img(c.image)}
            alt={t(c.headline)}
            loading="lazy"
            decoding="async"
          />
          {c.hotspots.map((h: any) => {
            const p = product(h.productId);
            return p ? (
              <Hotspot
                key={h.productId}
                product={p}
                x={h.x}
                y={h.y}
                preview={props.preview}
                onAdd={props.onAdd}
                onProduct={props.onProduct}
              />
            ) : null;
          })}
          {c.headline && <figcaption>{t(c.headline)}</figcaption>}
        </figure>
      );
    case "cinema-slider":
      return (
        <Slider
          slides={c.slides}
          autoplay={c.autoplay && !props.preview}
          interval={c.interval}
          render={(s: any) => (
            <>
              <img
                className="cine-cover"
                src={img(s.image)}
                alt={t(s.headline)}
                loading="lazy"
                decoding="async"
              />
              {(s.headline || s.link) && (
                <div className="cine-slide-text">
                  {s.headline && <h3>{t(s.headline)}</h3>}
                  <Button link={s.link} />
                </div>
              )}
            </>
          )}
        />
      );
    case "cinema-split":
      return (
        <div className={`cine-split is-${c.side}`}>
          <img
            className="cine-cover"
            src={img(c.image)}
            alt=""
            loading="lazy"
            decoding="async"
          />
          <div className="cine-split-text" data-vy-reveal="">
            <h2>{t(c.headline)}</h2>
            {c.body && <p>{t(c.body)}</p>}
            <Button link={c.cta} />
          </div>
        </div>
      );
    case "cinema-marquee": {
      const items = c.items.map((i: Text) => t(i)).filter(Boolean);
      return (
        <div
          className={`cine-marquee is-${c.speed}`}
          role="marquee"
          aria-label={items.join(" · ")}
        >
          <div className="cine-marquee-track" aria-hidden="true">
            {[...items, ...items].map((item: string, i: number) => (
              <span key={i}>{item}</span>
            ))}
          </div>
        </div>
      );
    }
    case "cinema-countdown":
      return (
        <Countdown
          headline={t(c.headline)}
          endsAt={c.endsAt}
          tone={c.tone}
          cta={<Button link={c.cta} />}
        />
      );
    case "cinema-quote":
      return (
        <blockquote className="cine-quote" data-vy-reveal="">
          <p>{t(c.quote)}</p>
          <footer>
            {c.author}
            {c.source && <cite>{t(c.source)}</cite>}
          </footer>
        </blockquote>
      );
    case "cinema-spotlight": {
      const p = c.productId ? product(c.productId) : undefined;
      const picture = c.image ? img(c.image) : p ? mediaImage(p.media) : "";
      const link: SiteLink | undefined = p
        ? { kind: "product", target: p.id }
        : c.category
          ? { kind: "category", target: c.category }
          : undefined;
      return (
        <div className="cine-spotlight">
          {picture && (
            <img
              className="cine-cover"
              src={picture}
              alt={p?.name ?? ""}
              loading="lazy"
              decoding="async"
            />
          )}
          <div className="cine-spotlight-text" data-vy-reveal="">
            <h2>{t(c.headline) || p?.name}</h2>
            {c.body && <p>{t(c.body)}</p>}
            <Button link={link} />
          </div>
        </div>
      );
    }
    case "cinema-stage":
      return (
        <div
          className="cine-stage"
          style={{ "--cine-rows": c.rows } as CSSProperties}
        >
          {c.items.map((item: any, i: number) => (
            <div
              key={i}
              className={`cine-stage-item is-${item.kind} is-${item.tone} is-${item.size}`}
              data-vy-reveal={item.motion !== "none" ? "" : undefined}
              data-cine-motion={item.motion}
              style={
                {
                  gridColumn: `${item.x} / span ${Math.min(item.w, 13 - item.x)}`,
                  gridRow: `${item.y} / span ${item.h}`,
                  transitionDelay: `${item.delay}ms`,
                } as CSSProperties
              }
            >
              {item.kind === "image" && item.image && (
                <img
                  src={img(item.image)}
                  alt={t(item.text)}
                  loading="lazy"
                  decoding="async"
                />
              )}
              {item.kind === "text" && <p>{t(item.text)}</p>}
              {item.kind === "app" && item.element && (
                <AppElement
                  element={item.element}
                  channel={props.channel}
                  preview={props.preview}
                />
              )}
              {item.kind === "button" &&
                (item.link ? (
                  <Button
                    link={{ ...item.link, label: item.link.label ?? item.text }}
                  />
                ) : (
                  <span className="cine-cta">{t(item.text)}</span>
                ))}
            </div>
          ))}
        </div>
      );
  }
  return null;
}

/** Muted, looping background video; it plays only where the shop allows motion and never in the studio. */
function HeroVideo({
  src,
  poster,
  preview,
}: {
  src: string;
  poster?: string;
  preview: boolean;
}) {
  const ref = useRef<HTMLVideoElement>(null);
  useEffect(() => {
    const v = ref.current;
    if (v && !preview && motionAllowed(v)) void v.play?.().catch(() => {});
  }, [src, preview]);
  return (
    <video
      ref={ref}
      className="cine-cover"
      src={src}
      poster={poster}
      muted
      loop
      playsInline
      preload="none"
      aria-hidden="true"
    />
  );
}

function Hotspot({
  product,
  x,
  y,
  preview,
  onAdd,
  onProduct,
}: {
  product: SiteProduct;
  x: number;
  y: number;
  preview: boolean;
  onAdd?: Props["onAdd"];
  onProduct?: Props["onProduct"];
}) {
  const w = useCinematicText();
  const [open, setOpen] = useState(false);
  return (
    <div
      className={`cine-hotspot${open ? " is-open" : ""}`}
      style={{ left: `${x}%`, top: `${y}%` }}
    >
      <button
        type="button"
        aria-expanded={open}
        aria-label={w("hotspot", { name: product.name })}
        onClick={() => setOpen(!open)}
      />
      {open && (
        <div
          className="cine-hotspot-card"
          role="dialog"
          aria-label={product.name}
        >
          <a
            href={`#product/${encodeURIComponent(product.id)}`}
            onClick={(e) => {
              if (preview || onProduct) e.preventDefault();
              if (!preview) onProduct?.(product.id);
            }}
          >
            {product.name}
          </a>
          <button
            type="button"
            className="cine-cta"
            disabled={preview || product.stock === 0}
            onClick={() => onAdd?.(product.id, 1)}
          >
            {w("addToCart")}
          </button>
        </div>
      )}
    </div>
  );
}

function Slider<T>({
  slides,
  autoplay,
  interval,
  render,
}: {
  slides: T[];
  autoplay: boolean;
  interval: number;
  render: (slide: T) => React.ReactNode;
}) {
  const w = useCinematicText();
  const [at, setAt] = useState(0);
  const [paused, setPaused] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (
      !autoplay ||
      paused ||
      slides.length < 2 ||
      !ref.current ||
      !motionAllowed(ref.current)
    )
      return;
    const timer = setInterval(
      () => setAt((i) => (i + 1) % slides.length),
      interval * 1000,
    );
    return () => clearInterval(timer);
  }, [autoplay, paused, interval, slides.length]);
  const n = slides.length;
  return (
    <div
      ref={ref}
      className="cine-slider"
      aria-roledescription="carousel"
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
      onFocus={() => setPaused(true)}
      onBlur={() => setPaused(false)}
    >
      <div className="cine-slides" style={{ "--cine-at": at } as CSSProperties}>
        {slides.map((s, i) => (
          <div
            key={i}
            className="cine-slide"
            role="group"
            aria-roledescription="slide"
            aria-label={w("slide", { n: i + 1, count: n })}
            aria-hidden={i !== at}
          >
            {render(s)}
          </div>
        ))}
      </div>
      {n > 1 && (
        <div className="cine-slider-controls">
          <button
            type="button"
            onClick={() => setAt((at + n - 1) % n)}
            aria-label={w("previous")}
          >
            ‹
          </button>
          {autoplay && (
            <button type="button" onClick={() => setPaused(!paused)}>
              {w(paused ? "play" : "pause")}
            </button>
          )}
          <button
            type="button"
            onClick={() => setAt((at + 1) % n)}
            aria-label={w("next")}
          >
            ›
          </button>
        </div>
      )}
    </div>
  );
}

function Countdown({
  headline,
  endsAt,
  tone,
  cta,
}: {
  headline: string;
  endsAt: string;
  tone: string;
  cta: React.ReactNode;
}) {
  const w = useCinematicText();
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  const left = remaining(endsAt, now);
  return (
    <div className={`cine-countdown is-${tone}`}>
      <h2>{headline}</h2>
      {left ? (
        <dl aria-live="off">
          {(["days", "hours", "minutes", "seconds"] as const).map((unit) => (
            <div key={unit}>
              <dt>{w(unit)}</dt>
              <dd>{String(left[unit]).padStart(2, "0")}</dd>
            </div>
          ))}
        </dl>
      ) : (
        <p>{w("ended")}</p>
      )}
      {left && cta}
    </div>
  );
}

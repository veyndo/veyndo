/** Scroll-driven scenes at run time: one passive scroll listener computes each scene's progress and writes CSS variables; intensity off or reduced motion shows every scene in its final, static state. A preview frame as tall as its page never scrolls, so each of its sections is drawn as it looks in the middle of the screen. */
import { motionAllowed } from "../../../../frontend/src/kit/tokens";

/** Scroll keyframes of a section (bounded tokens from the section style). */
export type Frame = {
  opacity?: number;
  x?: number;
  y?: number;
  scale?: number;
  rotate?: number;
  blur?: number;
};
export type ScrollScene = {
  start: number;
  end: number;
  from: Frame;
  to: Frame;
};
/** The neutral value of each animatable property. */
export const neutral: Required<Frame> = {
  opacity: 100,
  x: 0,
  y: 0,
  scale: 100,
  rotate: 0,
  blur: 0,
};
const clamp = (v: number, lo = 0, hi = 1) => Math.min(hi, Math.max(lo, v));
/** Progress of a scene from its start to its end (percent of the section's pass through the viewport), eased. */
export function sceneProgress(pass: number, start: number, end: number) {
  if (end <= start) return pass >= start / 100 ? 1 : 0;
  const k = clamp((pass * 100 - start) / (end - start));
  return k * k * (3 - 2 * k);
}
/** The CSS a scene frame resolves to at progress `k`; subtle intensity halves distances. */
export function frameAt(scene: ScrollScene, k: number, scale = 1) {
  const value = (key: keyof Frame) => {
    const from = scene.from[key] ?? neutral[key];
    const to = scene.to[key] ?? neutral[key];
    const v = from + (to - from) * k;
    return key === "opacity" || key === "scale"
      ? neutral[key] + (v - neutral[key]) * (key === "scale" ? scale : 1)
      : v * scale;
  };
  return {
    opacity: String(clamp(value("opacity") / 100)),
    transform: `translate(${value("x")}px, ${value("y")}px) scale(${value("scale") / 100}) rotate(${value("rotate")}deg)`,
    filter: value("blur") > 0.05 ? `blur(${value("blur")}px)` : "",
  };
}
/** How far a section has passed through the viewport: 0 when its top enters at the bottom, 1 when its bottom leaves at the top. */
export function passOf(
  rect: { top: number; height: number },
  viewport: number,
) {
  return clamp((viewport - rect.top) / (viewport + rect.height));
}

/** Whether this page is drawn in a frame that names the screen it stands for (`--site-vh`) and is itself as tall as the page. */
const unscrolled = (root: HTMLElement, view: Window) =>
  view.getComputedStyle(root).getPropertyValue("--site-vh").trim() !== "";

/** Drives every `[data-cine]` element below `root`; returns the cleanup. */
export function observeScenes(root: HTMLElement): () => void {
  const view = root.ownerDocument.defaultView;
  if (!view) return () => {};
  let frame = 0;
  const update = () => {
    frame = 0;
    const allowed = motionAllowed(root);
    const still = unscrolled(root, view);
    const owner = root.closest("[data-motion]");
    const scale = owner?.getAttribute("data-motion") === "subtle" ? 0.5 : 1;
    const viewport = view.innerHeight || 800;
    const width = root.clientWidth || view.innerWidth;
    const breakpoint = width > 1024 ? "b" : width > 640 ? "t" : "m";
    for (const el of root.querySelectorAll<HTMLElement>("[data-cine]")) {
      // The designer's timeline scrubbing pins a section to one progress value.
      const scrub = el
        .closest("[data-cine-scrub]")
        ?.getAttribute("data-cine-scrub");
      const pass =
        scrub != null
          ? Number(scrub) / 100
          : allowed
            ? still
              ? 0.5
              : passOf(el.getBoundingClientRect(), viewport)
            : 1;
      el.style.setProperty("--cine-pass", pass.toFixed(4));
      // Per viewport: the page's width picks the breakpoint (as the container queries do).
      const raw =
        el.getAttribute(`data-cine-scroll-${breakpoint}`) ??
        el.getAttribute("data-cine-scroll");
      if (raw) {
        try {
          const scene = JSON.parse(raw) as ScrollScene;
          const k =
            scrub != null || allowed
              ? sceneProgress(pass, scene.start, scene.end)
              : 1;
          const css = frameAt(scene, k, scale);
          el.style.opacity = css.opacity;
          el.style.transform = css.transform;
          el.style.filter = css.filter;
        } catch {
          // An unreadable scene keeps the static section.
        }
      }
      const steps = Number(el.getAttribute("data-cine-steps") || 0);
      if (steps)
        el.setAttribute(
          "data-cine-step",
          String(Math.min(steps - 1, Math.floor(pass * steps * 1.15))),
        );
    }
  };
  const schedule = () => {
    if (!frame) frame = view.requestAnimationFrame(update);
  };
  update();
  view.addEventListener("scroll", schedule, { passive: true, capture: true });
  view.addEventListener("resize", schedule);
  const mo = new view.MutationObserver(schedule);
  mo.observe(root, {
    subtree: true,
    childList: true,
    attributes: true,
    attributeFilter: [
      "data-cine-scrub",
      "data-cine-scroll-b",
      "data-cine-scroll-t",
      "data-cine-scroll-m",
    ],
  });
  return () => {
    view.removeEventListener("scroll", schedule, { capture: true });
    view.removeEventListener("resize", schedule);
    mo.disconnect();
    if (frame) view.cancelAnimationFrame(frame);
  };
}

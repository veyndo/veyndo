/** Scene and timeline of one section: scroll keyframes per viewport (start/end on the scroll pass, from/to frames), presets, preview scrubbing and playback, and the shop's motion intensity; every change is one typed command. */
import { useEffect, useRef, useState } from "react";
import {
  sceneBounds,
  type Block,
  type SceneFrame,
  type ScrollScene,
  type SectionStyle,
} from "../model";
import { useCanvas } from "./canvas-context";
import { useMeasures } from "../../../../frontend/src/shared/i18n/measures";
import { useWysiwygText } from "./wysiwyg-i18n";
import {
  useCinematicText,
  type CinematicWord,
} from "../cinematic/cinematic-i18n";

/** Ready-made scroll scenes; "custom" keeps whatever the merchant set. */
export const scenePresets: Record<string, ScrollScene | null> = {
  none: null,
  fadeUp: { start: 0, end: 40, from: { opacity: 0, y: 80 }, to: {} },
  zoomOut: { start: 10, end: 90, from: { scale: 115 }, to: { scale: 100 } },
  drift: { start: 0, end: 100, from: { y: 120 }, to: { y: -120 } },
  slideIn: { start: 0, end: 45, from: { opacity: 0, x: -160 }, to: {} },
  blurIn: { start: 0, end: 40, from: { opacity: 0, blur: 16 }, to: {} },
  tilt: { start: 0, end: 60, from: { rotate: -6, scale: 94 }, to: {} },
};
const properties = Object.keys(sceneBounds) as (keyof SceneFrame)[];
const neutral: Required<SceneFrame> = {
  opacity: 100,
  x: 0,
  y: 0,
  scale: 100,
  rotate: 0,
  blur: 0,
};
/** The preset a scene matches, else custom. */
export function presetOf(scene: ScrollScene | null | undefined) {
  if (!scene) return "none";
  // Stored scenes come back with their keys sorted; compare by value, not by key order.
  const canonical = (v: unknown): string =>
    v && typeof v === "object"
      ? `{${Object.keys(v)
          .sort()
          .map((k) => `${k}:${canonical((v as Record<string, unknown>)[k])}`)
          .join(",")}}`
      : JSON.stringify(v);
  const found = Object.entries(scenePresets).find(
    ([, p]) => p && canonical(p) === canonical(scene),
  );
  return found ? found[0] : "custom";
}
/** Drops neutral values so stored frames stay minimal. */
const trimmed = (frame: SceneFrame): SceneFrame =>
  Object.fromEntries(
    Object.entries(frame).filter(
      ([k, v]) => v !== neutral[k as keyof SceneFrame],
    ),
  );

export default function TimelinePanel({
  block,
  onClose,
  inline = false,
}: {
  block: Block;
  onClose?: () => void;
  /** In the inspector at full size, without the toolbar panel frame and close button. */
  inline?: boolean;
}) {
  const canvas = useCanvas(),
    w = useWysiwygText(),
    c = useCinematicText(),
    { rate } = useMeasures();
  const [playing, setPlaying] = useState(false);
  const frame = useRef(0);
  useEffect(
    () => () => {
      cancelAnimationFrame(frame.current);
      canvas?.setScrub(null);
    },
    [],
  );
  if (!canvas) return null;
  const breakpoint = canvas.breakpoint;
  const own = block.style?.[breakpoint] ?? {};
  // Tablet and mobile inherit the base scene until they set their own.
  const scene: ScrollScene | null =
    own.scroll !== undefined
      ? own.scroll
      : breakpoint === "base"
        ? null
        : (block.style?.base?.scroll ?? null);
  const save = (next: ScrollScene | null) => {
    const style: SectionStyle = { ...own, scroll: next };
    if (next === null && breakpoint === "base") delete style.scroll;
    canvas.d.dispatch([
      {
        op: "setStyle",
        target: block.id,
        breakpoint,
        style: Object.keys(style).length ? style : null,
      },
    ]);
  };
  const scrub = canvas.scrub?.id === block.id ? canvas.scrub.value : null;
  const play = () => {
    if (playing) {
      cancelAnimationFrame(frame.current);
      setPlaying(false);
      canvas.setScrub(null);
      return;
    }
    setPlaying(true);
    const started = performance.now();
    const step = (now: number) => {
      const value = Math.min(100, ((now - started) / 2400) * 100);
      canvas.setScrub({ id: block.id, value: Math.round(value) });
      if (value < 100) frame.current = requestAnimationFrame(step);
      else setPlaying(false);
    };
    frame.current = requestAnimationFrame(step);
  };
  const intensity = canvas.d.draft?.theme.motion ?? "off";
  const viewport = w(breakpoint === "base" ? "desktop" : breakpoint);
  return (
    <div
      className={
        inline
          ? "designer-timeline is-inline"
          : "designer-toolbar-panel designer-timeline"
      }
      role="group"
      aria-label={c("timeline")}
    >
      <p>
        <strong>{c("timeline")}</strong>
        <br />
        <small>{c("timelineHint", { viewport })}</small>
      </p>
      <label>
        {c("preset")}
        <select
          value={presetOf(scene)}
          onChange={(e) =>
            e.target.value !== "custom" &&
            save(scenePresets[e.target.value] ?? null)
          }
        >
          {[...Object.keys(scenePresets), "custom"].map((p) => (
            <option key={p} value={p} disabled={p === "custom"}>
              {c(`preset-${p}` as CinematicWord)}
            </option>
          ))}
        </select>
      </label>
      {scene && (
        <>
          <div
            className="designer-timeline-track"
            style={
              {
                "--start": `${scene.start}%`,
                "--end": `${scene.end}%`,
                "--scrub": `${scrub ?? -10}%`,
              } as React.CSSProperties
            }
          >
            <span className="designer-timeline-range" />
            {scrub !== null && <span className="designer-timeline-head" />}
          </div>
          <label>
            {c("start", { value: rate(scene.start) })}
            <input
              type="range"
              min={0}
              max={99}
              value={scene.start}
              onChange={(e) =>
                save({
                  ...scene,
                  start: Math.min(Number(e.target.value), scene.end - 1),
                })
              }
            />
          </label>
          <label>
            {c("end", { value: rate(scene.end) })}
            <input
              type="range"
              min={1}
              max={100}
              value={scene.end}
              onChange={(e) =>
                save({
                  ...scene,
                  end: Math.max(Number(e.target.value), scene.start + 1),
                })
              }
            />
          </label>
          <div className="designer-timeline-frames">
            {(["from", "to"] as const).map((side) => (
              <fieldset key={side}>
                <legend>{c(side)}</legend>
                {properties.map((p) => (
                  <label key={p}>
                    {c(`p.${p}` as CinematicWord)}{" "}
                    <output>{scene[side][p] ?? neutral[p]}</output>
                    <input
                      type="range"
                      min={sceneBounds[p][0]}
                      max={sceneBounds[p][1]}
                      value={scene[side][p] ?? neutral[p]}
                      onChange={(e) =>
                        save({
                          ...scene,
                          [side]: trimmed({
                            ...scene[side],
                            [p]: Number(e.target.value),
                          }),
                        })
                      }
                    />
                  </label>
                ))}
              </fieldset>
            ))}
          </div>
          <label>
            {c("scrub", { value: rate(scrub ?? 100) })}
            <input
              type="range"
              min={0}
              max={100}
              value={scrub ?? 100}
              onChange={(e) =>
                canvas.setScrub({ id: block.id, value: Number(e.target.value) })
              }
            />
          </label>
          <button type="button" onClick={play}>
            {c(playing ? "stopPreview" : "playPreview")}
          </button>
        </>
      )}
      <label>
        {c("shopMotion")}
        <select
          value={intensity}
          onChange={(e) =>
            canvas.d.dispatch([
              { op: "setTheme", token: "motion", value: e.target.value },
            ])
          }
        >
          {(["off", "subtle", "expressive"] as const).map((m) => (
            <option key={m} value={m}>
              {c(`intensity-${m}`)}
            </option>
          ))}
        </select>
      </label>
      <small>{c("reducedNote")}</small>
      {!inline && (
        <button type="button" onClick={onClose}>
          {w("close")}
        </button>
      )}
    </div>
  );
}

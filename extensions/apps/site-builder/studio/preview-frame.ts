/** What every preview frame of the designer shares: its empty document, the shop's static styles inside it and the screen it stands for. */
import type { CSSProperties } from "react";

export const frameSource =
  "<!doctype html><html><head><meta name='viewport' content='width=device-width, initial-scale=1'></head><body></body></html>";
/** Width and height of the screens a page is previewed on. */
export const screens = {
  desktop: { width: 1280, height: 800 },
  tablet: { width: 768, height: 1024 },
  mobile: { width: 390, height: 844 },
} as const;
/** A frame is as tall as its page, so its own height says nothing about the screen; sections that fill the screen read this one. */
export const screenStyle = (device: keyof typeof screens) =>
  ({ "--site-vh": `${screens[device].height / 100}px` }) as CSSProperties;
/** Puts the owned static styles and `rules` into the frame and returns the element to draw in. No scripts, source HTML, secrets or preview cookies enter it. */
export function prepareFrame(
  frame: HTMLIFrameElement | null,
  language: string,
  rules: string,
) {
  const doc = frame?.contentDocument;
  if (!doc) return;
  doc.head.replaceChildren();
  for (const source of document.head.querySelectorAll(
    'link[rel="stylesheet"],style',
  ))
    doc.head.append(source.cloneNode(true));
  const style = doc.createElement("style");
  style.textContent = `html,body{overflow:hidden}body{margin:0;background:#fff}${rules}`;
  doc.head.append(style);
  doc.documentElement.lang = language;
  return doc.body;
}

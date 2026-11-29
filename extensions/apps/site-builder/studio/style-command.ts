/** One style change of a section at a breakpoint as a typed command; keys set to undefined are removed. */
import type { Block, Breakpoint, SectionStyle } from "../model";
import type { Command } from "../commands";

/** Changes one style key at the current breakpoint; `undefined` removes the key. */
export function styleCommand(
  block: Block,
  breakpoint: Breakpoint,
  patch: Partial<SectionStyle>,
): Command {
  const next: Record<string, unknown> = {
    ...block.style?.[breakpoint],
    ...patch,
  };
  for (const key of Object.keys(next))
    if (next[key] === undefined) delete next[key];
  return {
    op: "setStyle",
    target: block.id,
    breakpoint,
    style: Object.keys(next).length ? (next as SectionStyle) : null,
  };
}

/** Readable connected overview of the persisted graph; selecting a node opens its matching editor card. */
import { useId } from "react";
import type { Pipeline } from "./pipeline-types";
import { flowLayout } from "./flow-layout";
import { useAutomationText } from "../../../../../frontend/src/shared/i18n/automation-i18n";
/** A step and the distance from one to the next, in the units of the drawing. */
const step = { width: 180, height: 70, across: 220, down: 112, margin: 24 };
export default function FlowTopology({
  value,
  labels = {},
  onSelect,
}: {
  value: Pipeline;
  labels?: Record<string, string>;
  onSelect?: (id: string) => void;
}) {
  const marker = useId().replaceAll(":", "");
  const { a } = useAutomationText();
  const layout = flowLayout(value);
  const corner = (place: { column: number; row: number }) => ({
    x: step.margin + place.column * step.across,
    y: step.margin + place.row * step.down,
  });
  const width =
    2 * step.margin + step.width + (layout.columns - 1) * step.across;
  const height = 2 * step.margin + step.height + (layout.rows - 1) * step.down;
  return (
    <div className="flow-topology">
      <svg
        viewBox={`0 0 ${width} ${height}`}
        width={width}
        height={height}
        aria-label={a("pipeline")}
        role="img"
      >
        <defs>
          <marker
            id={marker}
            viewBox="0 0 10 10"
            refX="9"
            refY="5"
            markerWidth="5"
            markerHeight="5"
            orient="auto"
          >
            <path d="M 0 0 L 10 5 L 0 10 z" fill="currentColor" />
          </marker>
        </defs>
        {layout.edges.map(({ from, to, branch, through }) => {
          const start = corner(layout.places.get(from)!),
            end = corner(layout.places.get(to)!);
          const center = step.width / 2;
          const leave = {
            x:
              start.x +
              center +
              (branch === "yes" ? -30 : branch === "no" ? 30 : 0),
            y: start.y + step.height,
          };
          // Between two rows a line bends; beside a step it runs straight down.
          let at = leave,
            path = `M ${leave.x} ${leave.y}`;
          const bend = (x: number, y: number) => {
            const half = (at.y + y) / 2;
            path += ` C ${at.x} ${half}, ${x} ${half}, ${x} ${y}`;
            at = { x, y };
          };
          for (const lane of through) {
            const { x, y } = corner(lane);
            bend(x + center, y);
            path += ` V ${(at = { x: at.x, y: y + step.height }).y}`;
          }
          bend(end.x + center, end.y);
          // The answer stands on the side the line does not turn to.
          const right = (through.length ? corner(through[0]) : end).x + center;
          const before = right > leave.x;
          return (
            <g
              key={`${from}-${to}-${branch}`}
              className={branch === "no" ? "edge-no" : "edge-yes"}
            >
              <path
                d={path}
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
                markerEnd={`url(#${marker})`}
              />
              {branch !== "next" && (
                <text
                  x={leave.x + (before ? -8 : 8)}
                  y={leave.y + 15}
                  textAnchor={before ? "end" : "start"}
                >
                  {a(branch)}
                </text>
              )}
            </g>
          );
        })}
        {value.nodes.map((n, i) => {
          const pos = corner(layout.places.get(n.id)!);
          const label =
            labels[n.id] ??
            (n.kind === "action"
              ? a(n.action)
              : a(
                  n.kind === "delay"
                    ? "delay"
                    : n.kind === "stop"
                      ? "stop"
                      : "condition",
                ));
          const focus = () =>
            onSelect
              ? onSelect(n.id)
              : document
                  .getElementById(`flow-node-${n.id}`)
                  ?.scrollIntoView({ block: "center", behavior: "smooth" });
          return (
            <g
              key={n.id}
              transform={`translate(${pos.x} ${pos.y})`}
              tabIndex={0}
              role="button"
              aria-label={`${i + 1} ${label}`}
              onClick={focus}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  focus();
                }
              }}
            >
              <rect
                width={step.width}
                height={step.height}
                rx="12"
                className={value.entry === n.id ? "flow-start" : ""}
              />
              <text x="12" y="25">
                {String(i + 1).padStart(2, "0")} ·{" "}
                {n.kind === "condition"
                  ? "◇"
                  : n.kind === "delay"
                    ? "◷"
                    : n.kind === "stop"
                      ? "■"
                      : "↗"}
              </text>
              <text x="12" y="48">
                <title>{label}</title>
                {label.length > 24 ? label.slice(0, 22) + "…" : label}
              </text>
            </g>
          );
        })}
      </svg>
    </div>
  );
}

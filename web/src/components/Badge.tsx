import type { JSX } from "solid-js";

export type BadgeTone = "neutral" | "ok" | "warn" | "danger" | "today" | "muted";

export function Badge(props: { tone?: BadgeTone; children: JSX.Element }) {
  const tone = () => props.tone ?? "neutral";
  return <span class={tone() === "neutral" ? "badge" : `badge badge-${tone()}`}>{props.children}</span>;
}

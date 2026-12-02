import { Show, type JSX } from "solid-js";
import { ApiError } from "../api/client";
import type { Brand } from "../api/portal";
import { BRAND_CHIP } from "../lib/format";
import { Badge, type BadgeTone } from "./Badge";
import { Button } from "./Button";
import { Icon } from "./Icon";

/** Brand chip + two-line text (prototype: .pay). `onOpen` turns the first line into a button. */
export function PayCell(props: { brand: Brand; title: string; sub?: JSX.Element; onOpen?: () => void; openLabel?: string }) {
  return (
    <span class="pay">
      <span class="chip" aria-hidden="true">
        {BRAND_CHIP[props.brand]}
      </span>
      <span class="two-line">
        <b>
          <Show when={props.onOpen} fallback={props.title}>
            {(open) => (
              <button type="button" class="rowlink" onClick={() => open()()} aria-label={props.openLabel}>
                {props.title}
              </button>
            )}
          </Show>
        </b>
        <Show when={props.sub}>
          <span>{props.sub}</span>
        </Show>
      </span>
    </span>
  );
}

export function StatusBadge(props: { label: string; tone: BadgeTone }) {
  return <Badge tone={props.tone}>{props.label}</Badge>;
}

/** Error with "Tentar de novo". 401 and 503 are handled globally (sign in / out of service). */
export function RetryState(props: { error: unknown; onRetry: () => void; what?: string }) {
  const network = () => props.error instanceof ApiError && props.error.isNetwork;
  return (
    <div class="retry" role="alert">
      <Icon name="alert" />
      <b>{network() ? "Sem conexão com o portal" : `Não foi possível carregar ${props.what ?? "esta parte"}`}</b>
      <span>{network() ? "Confira sua internet e tente de novo." : "Tente de novo em alguns instantes."}</span>
      <Button variant="outline" size="sm" onClick={() => props.onRetry()}>
        Tentar de novo
      </Button>
    </div>
  );
}

/** One day per line; the button toggles its panel (prototype: .day-row). */
export function DayRow(props: {
  id: string;
  panelId: string;
  open: boolean;
  onToggle: () => void;
  name: string;
  date: string;
  badge?: JSX.Element;
  count: string;
  total: string;
  class?: string;
}) {
  return (
    <button
      type="button"
      class={`day-row ${props.class ?? ""}`}
      id={props.id}
      aria-expanded={props.open ? "true" : "false"}
      aria-controls={props.panelId}
      onClick={() => props.onToggle()}
    >
      <Icon name="chevron" class="chev" />
      <span class="day-nm">
        <b>{props.name}</b>
        <span>{props.date}</span>
      </span>
      {props.badge}
      <span class="day-ct">{props.count}</span>
      <span class="day-tt num">{props.total}</span>
    </button>
  );
}

/** Up/down change versus a base (e.g. "+12%" vs yesterday). */
export function Delta(props: { text: string; down?: boolean }) {
  return (
    <span class={props.down ? "delta down" : "delta"}>
      <Icon name={props.down ? "down" : "up"} />
      {props.text}
    </span>
  );
}

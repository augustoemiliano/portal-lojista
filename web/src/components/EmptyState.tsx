import { Show, type JSX } from "solid-js";
import { Icon, type IconName } from "./Icon";

export function EmptyState(props: { title: string; description?: string; icon?: IconName; action?: JSX.Element }) {
  return (
    <div class="empty">
      <Icon name={props.icon ?? "inbox"} />
      <b>{props.title}</b>
      <Show when={props.description}>
        <span>{props.description}</span>
      </Show>
      <Show when={props.action}>
        <div class="empty-action">{props.action}</div>
      </Show>
    </div>
  );
}

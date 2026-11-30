import { Show, type JSX } from "solid-js";

export type BlockProps = {
  title?: string;
  description?: string;
  /** Controls on the right side of the header. */
  actions?: JSX.Element;
  footer?: JSX.Element;
  /** Wraps children in the default padding. Turn off for tables and empty states. */
  padded?: boolean;
  /** Section label when there is no title. */
  label?: string;
  children?: JSX.Element;
};

/** Card surface used for every content block (prototype: .block). */
export function Block(props: BlockProps) {
  return (
    <section class="block" aria-label={props.title ? undefined : props.label}>
      <Show when={props.title || props.actions}>
        <div class="block-head">
          <div>
            <Show when={props.title}>
              <h2>{props.title}</h2>
            </Show>
            <Show when={props.description}>
              <p class="sub">{props.description}</p>
            </Show>
          </div>
          {props.actions}
        </div>
      </Show>
      <Show when={props.padded ?? true} fallback={props.children}>
        <div class="block-body">{props.children}</div>
      </Show>
      <Show when={props.footer}>
        <div class="block-foot">{props.footer}</div>
      </Show>
    </section>
  );
}

import { Show, splitProps, type JSX } from "solid-js";

export type ButtonVariant = "primary" | "outline" | "ghost";
export type ButtonSize = "sm" | "md" | "lg";

export type ButtonProps = JSX.ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: ButtonVariant;
  size?: ButtonSize;
  block?: boolean;
  /** Shows a spinner, keeps the label for screen readers and blocks repeat clicks. */
  loading?: boolean;
};

export function Button(props: ButtonProps) {
  const [local, rest] = splitProps(props, ["variant", "size", "block", "loading", "class", "children", "disabled", "type"]);
  const classes = () =>
    [
      "btn",
      `btn-${local.variant ?? "primary"}`,
      local.size && local.size !== "md" ? `btn-${local.size}` : "",
      local.block ? "btn-block" : "",
      local.loading ? "is-busy" : "",
      local.class ?? "",
    ]
      .filter(Boolean)
      .join(" ");

  return (
    <button
      {...rest}
      type={local.type ?? "button"}
      class={classes()}
      disabled={local.disabled || local.loading}
      aria-busy={local.loading ? "true" : undefined}
    >
      <Show when={local.loading}>
        <span class="spin" aria-hidden="true" />
      </Show>
      {local.children}
    </button>
  );
}

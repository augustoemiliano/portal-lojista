import { createUniqueId, Show, splitProps, type JSX } from "solid-js";
import { Icon, type IconName } from "./Icon";

export type FieldProps = Omit<JSX.InputHTMLAttributes<HTMLInputElement>, "id"> & {
  label: string;
  /** Validation message. When set, the input is marked invalid and points to it. */
  error?: string | undefined;
  hint?: string | undefined;
  id?: string;
  /** Leading icon inside the input. */
  icon?: IconName;
  /** Content placed inside the input on the right (e.g. the show/hide password button). */
  trailing?: JSX.Element;
  /** Replaces the plain label, e.g. a label row with a link on the right. */
  labelRow?: (label: JSX.Element) => JSX.Element;
  /** Extra ids for aria-describedby (e.g. a requirements list below the input). */
  describedBy?: string;
  /** Rendered between the input and the error (e.g. password requirements). */
  below?: JSX.Element;
};

/** Label + input + hint + error, wired with aria-invalid and aria-describedby. */
export function Field(props: FieldProps) {
  const [local, rest] = splitProps(props, [
    "label",
    "error",
    "hint",
    "id",
    "class",
    "icon",
    "trailing",
    "labelRow",
    "describedBy",
    "below",
  ]);
  const autoId = createUniqueId();
  const id = () => local.id ?? `field-${autoId}`;
  const hintId = () => `${id()}-hint`;
  const errorId = () => `${id()}-error`;
  const describedBy = () =>
    [local.hint ? hintId() : "", local.describedBy ?? "", local.error ? errorId() : ""].filter(Boolean).join(" ") ||
    undefined;

  const label = <label for={id()}>{local.label}</label>;
  const input = (
    <input
      {...rest}
      id={id()}
      class={["input", local.class ?? ""].filter(Boolean).join(" ")}
      aria-invalid={local.error ? "true" : undefined}
      aria-describedby={describedBy()}
    />
  );
  const wrapClass = () => [local.icon ? "with-ico" : "", local.trailing ? "with-ico pw" : ""].filter(Boolean).join(" ");

  return (
    <div class="field">
      {local.labelRow ? local.labelRow(label) : label}
      <Show when={local.icon || local.trailing} fallback={input}>
        <div class={wrapClass()}>
          <Show when={local.icon}>{(name) => <Icon name={name()} />}</Show>
          {input}
          {local.trailing}
        </div>
      </Show>
      <Show when={local.hint}>
        <span class="field-hint" id={hintId()}>
          {local.hint}
        </span>
      </Show>
      {local.below}
      <Show when={local.error}>
        <span class="err" id={errorId()}>
          {local.error}
        </span>
      </Show>
    </div>
  );
}

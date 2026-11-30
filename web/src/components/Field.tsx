import { createUniqueId, Show, splitProps, type JSX } from "solid-js";

export type FieldProps = Omit<JSX.InputHTMLAttributes<HTMLInputElement>, "id"> & {
  label: string;
  /** Validation message. When set, the input is marked invalid and points to it. */
  error?: string | undefined;
  hint?: string | undefined;
  id?: string;
};

/** Label + input + hint + error, wired with aria-invalid and aria-describedby. */
export function Field(props: FieldProps) {
  const [local, rest] = splitProps(props, ["label", "error", "hint", "id", "class"]);
  const autoId = createUniqueId();
  const id = () => local.id ?? `field-${autoId}`;
  const hintId = () => `${id()}-hint`;
  const errorId = () => `${id()}-error`;
  const describedBy = () =>
    [local.hint ? hintId() : "", local.error ? errorId() : ""].filter(Boolean).join(" ") || undefined;

  return (
    <div class="field">
      <label for={id()}>{local.label}</label>
      <input
        {...rest}
        id={id()}
        class={["input", local.class ?? ""].filter(Boolean).join(" ")}
        aria-invalid={local.error ? "true" : undefined}
        aria-describedby={describedBy()}
      />
      <Show when={local.hint}>
        <span class="field-hint" id={hintId()}>
          {local.hint}
        </span>
      </Show>
      <Show when={local.error}>
        <span class="err" id={errorId()}>
          {local.error}
        </span>
      </Show>
    </div>
  );
}

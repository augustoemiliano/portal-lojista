import { createSignal, createUniqueId, For, Show, splitProps, type JSX } from "solid-js";
import { Field, type FieldProps } from "./Field";

export type PasswordFieldProps = Omit<FieldProps, "type" | "trailing" | "autocomplete" | "below"> & {
  /** "current-password" to sign in, "new-password" to create one (lets managers suggest one). */
  autocomplete: "current-password" | "new-password";
  /** Shows the rules for a new password and ticks them as the user types. */
  showRequirements?: boolean;
};

/** The three rules of the contract's NewPassword. The core validates them again. */
export const PASSWORD_RULES = [
  { key: "len", label: "8 caracteres ou mais", test: (v: string) => v.length >= 8 },
  { key: "num", label: "1 número", test: (v: string) => /\d/.test(v) },
  { key: "up", label: "1 letra maiúscula", test: (v: string) => /[A-ZÀ-Ý]/.test(v) },
] as const;

export const meetsPasswordRules = (v: string) => PASSWORD_RULES.every((r) => r.test(v));

/** Password input with a show/hide button and, optionally, the live requirements list. */
export function PasswordField(props: PasswordFieldProps) {
  const [local, rest] = splitProps(props, ["showRequirements", "value", "onInput"]);
  const [visible, setVisible] = createSignal(false);
  const reqsId = `pw-reqs-${createUniqueId()}`;
  const value = () => (typeof local.value === "string" ? local.value : "");

  const toggle = (
    <button
      type="button"
      class="pw-toggle"
      aria-pressed={visible() ? "true" : "false"}
      aria-label="Mostrar senha"
      onClick={() => setVisible(!visible())}
    >
      {visible() ? "Ocultar" : "Mostrar"}
    </button>
  );

  const reqs: JSX.Element = (
    <Show when={local.showRequirements}>
      <ul class="reqs" id={reqsId}>
        <For each={PASSWORD_RULES}>{(r) => <li classList={{ ok: r.test(value()) }}>{r.label}</li>}</For>
      </ul>
    </Show>
  );

  return (
    <Field
      {...rest}
      value={local.value}
      onInput={local.onInput}
      type={visible() ? "text" : "password"}
      icon="lock"
      spellcheck={false}
      autocapitalize="none"
      trailing={toggle}
      below={reqs}
      {...(local.showRequirements ? { describedBy: reqsId } : {})}
    />
  );
}

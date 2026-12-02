import { createSignal } from "solid-js";

/** Same e-mail check as the prototype. The core validates again and wins. */
export const isEmail = (v: string) => /^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/.test(v.trim());

export const onlyDigits = (v: string) => v.replace(/\D/g, "");

/** Formats up to 14 digits as 00.000.000/0000-00 while typing (display only). */
export function maskCnpj(value: string): string {
  const d = onlyDigits(value).slice(0, 14);
  if (d.length > 12) return d.replace(/^(\d{2})(\d{3})(\d{3})(\d{4})(\d{0,2})/, "$1.$2.$3/$4-$5");
  if (d.length > 8) return d.replace(/^(\d{2})(\d{3})(\d{3})(\d{0,4})/, "$1.$2.$3/$4");
  if (d.length > 5) return d.replace(/^(\d{2})(\d{3})(\d{0,3})/, "$1.$2.$3");
  if (d.length > 2) return d.replace(/^(\d{2})(\d{0,3})/, "$1.$2");
  return d;
}

/**
 * Field errors of one form, from local checks or from the core's `errors[].field`.
 * `set` replaces them all; `clear(name)` drops one when the user edits that field.
 */
export function createFieldErrors<K extends string>() {
  const [errors, setErrors] = createSignal<Partial<Record<K, string>>>({});
  return {
    get: (name: K) => errors()[name],
    set: (next: Partial<Record<K, string>>) => setErrors(() => next),
    clear: (name: K) => setErrors((prev) => (prev[name] ? { ...prev, [name]: undefined } : prev)),
    any: () => Object.values(errors()).some(Boolean),
  };
}

/** Keeps only the core errors that belong to fields this form shows. */
export function pickFieldErrors<K extends string>(fields: readonly K[], fromApi: Record<string, string>) {
  const out: Partial<Record<K, string>> = {};
  for (const f of fields) if (fromApi[f]) out[f] = fromApi[f];
  return out;
}

/** Moves focus to the first invalid control of a form, after the DOM has updated. */
export function focusFirstInvalid(form: HTMLElement | undefined) {
  queueMicrotask(() => {
    form?.querySelector<HTMLElement>('[aria-invalid="true"] input, input[aria-invalid="true"], [aria-invalid="true"]')?.focus();
  });
}

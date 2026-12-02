import { A } from "@solidjs/router";
import { For, onMount, Show, type JSX } from "solid-js";
import { Icon } from "../components/Icon";
import { LogoMark, PRODUCT_NAME } from "../components/Logo";

/** Two-column entry layout (prototype: .split): the form, and the product panel on desktop. */
export function AuthSplit(props: { panelLabel: string; panel: JSX.Element; children: JSX.Element }) {
  return (
    <div class="split">
      <main id="conteudo" class="split-form gutter" tabindex="-1">
        <div class="split-form-in">
          <A class="logo logo-lg logo-mobile" href="/entrar" aria-label={`${PRODUCT_NAME}, voltar para entrar`}>
            <LogoMark />
          </A>
          {props.children}
        </div>
      </main>
      <aside class="panel" aria-label={props.panelLabel}>
        <span class="brandline">
          <span class="logo">
            <LogoMark />
          </span>
          <span class="pname">{PRODUCT_NAME}</span>
        </span>
        {props.panel}
      </aside>
    </div>
  );
}

export type Step = { title: string; text: string };

/** Numbered steps in the panel. `current` is 1-based; past steps are marked done. */
export function Stepper(props: { steps: Step[]; current: number }) {
  return (
    <ol class="stepper">
      <For each={props.steps}>
        {(s, i) => (
          <li
            classList={{ "is-now": i() + 1 === props.current, "is-done": i() + 1 < props.current }}
            aria-current={i() + 1 === props.current ? "step" : undefined}
          >
            <i>{i() + 1}</i>
            <div>
              <b>{s.title}</b>
              <span>{s.text}</span>
            </div>
          </li>
        )}
      </For>
    </ol>
  );
}

/** Form-level message (prototype: .alert). Announced when it appears. */
export function Alert(props: { title?: string | undefined; children?: JSX.Element; tone?: "danger" | "warn" }) {
  return (
    <div class={props.tone === "warn" ? "alert alert-warn" : "alert"} role="alert">
      <Icon name="alert" />
      <div>
        <Show when={props.title}>
          <b>{props.title}</b>
        </Show>
        {props.children}
      </div>
    </div>
  );
}

/** Standalone status page (prototype: .solo): 404, session expired, out of service. */
export function StatusPage(props: { badge: JSX.Element; title: string; children?: JSX.Element; actions: JSX.Element; foot?: JSX.Element }) {
  let heading!: HTMLHeadingElement;
  // Like the prototype: land on the title so screen readers announce what happened.
  onMount(() => heading.focus());
  return (
    <main id="conteudo" class="solo gutter" tabindex="-1">
      <A class="brandline" href="/entrar" aria-label={`${PRODUCT_NAME}, voltar para entrar`}>
        <span class="logo">
          <LogoMark />
        </span>
        <span class="pname">{PRODUCT_NAME}</span>
      </A>
      {props.badge}
      <div>
        <h1 ref={heading} tabindex="-1">
          {props.title}
        </h1>
        {props.children}
      </div>
      <div class="actions">{props.actions}</div>
      {props.foot}
    </main>
  );
}

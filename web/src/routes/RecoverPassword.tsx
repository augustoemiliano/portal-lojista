import { A } from "@solidjs/router";
import { createSignal, Match, onMount, Show, Switch } from "solid-js";
import { confirmPasswordReset, requestPasswordReset } from "../api/auth";
import { ApiError } from "../api/client";
import { Badge } from "../components/Badge";
import { Button } from "../components/Button";
import { Field } from "../components/Field";
import { meetsPasswordRules, PasswordField } from "../components/PasswordField";
import { showToast } from "../components/Toast";
import { Alert, AuthSplit, Stepper, type Step } from "../layout/AuthLayout";
import { createFieldErrors, focusFirstInvalid, isEmail, pickFieldErrors } from "../lib/forms";
import { usePageTitle } from "../lib/title";

const STEPS: Step[] = [
  { title: "Informe o e-mail", text: "O mesmo que você usa para entrar." },
  { title: "Abra o link", text: "Ele chega por e-mail e vale por 30 minutos." },
  { title: "Crie a senha nova", text: "A anterior deixa de valer na hora." },
];

type View = "request" | "sent" | "new" | "done" | "invalid";

/**
 * Reads the reset token from the URL fragment (`#token=...`), as the contract asks, and removes
 * it from the address bar right away so it does not stay in history or get shared.
 */
export function takeResetToken(): string | null {
  const params = new URLSearchParams(window.location.hash.slice(1));
  const token = params.get("token");
  if (token !== null) history.replaceState(history.state, "", window.location.pathname + window.location.search);
  return token && token.length >= 32 && token.length <= 128 ? token : token === null ? null : "";
}

export function RecoverPassword() {
  usePageTitle("Recuperar senha");
  const token = takeResetToken();
  const [view, setView] = createSignal<View>(token === null ? "request" : token ? "new" : "invalid");
  const [busy, setBusy] = createSignal(false);
  const [failure, setFailure] = createSignal<{ title: string; detail?: string | undefined } | null>(null);
  const [email, setEmail] = createSignal("");
  const [password, setPassword] = createSignal("");
  const errEmail = createFieldErrors<"email">();
  const errPw = createFieldErrors<"new_password">();
  let formRequest!: HTMLFormElement;
  let formNew!: HTMLFormElement;

  const stepNow = () => ({ request: 1, sent: 2, new: 3, invalid: 2, done: 4 })[view()];

  const show = (next: View) => {
    setFailure(null);
    setView(next);
    queueMicrotask(() => {
      const target = next === "request" ? document.getElementById("rec-email") : document.querySelector<HTMLElement>("#conteudo h1");
      target?.focus();
    });
  };

  const fail = (err: ApiError) => {
    if (err.isNetwork) setFailure({ title: "Não foi possível conectar.", detail: "Confira sua internet e tente de novo." });
    else if (err.problem && err.status !== 503) setFailure({ title: err.problem.title, detail: err.problem.detail });
    else if (err.status !== 503) setFailure({ title: "Não foi possível continuar agora.", detail: "Tente de novo em alguns minutos." });
  };

  const sendLink = async (resend = false) => {
    setBusy(true);
    try {
      await requestPasswordReset(email().trim());
      if (resend) showToast("Link reenviado. Ele vale por 30 minutos.");
      else show("sent");
    } catch (err) {
      if (!(err instanceof ApiError)) throw err;
      if (err.status === 422 && err.problem?.errors?.length) {
        if (resend) show("request");
        errEmail.set(pickFieldErrors(["email"], err.fieldErrors));
        if (!errEmail.any()) fail(err);
        focusFirstInvalid(formRequest);
      } else fail(err);
    } finally {
      setBusy(false);
    }
  };

  const submitRequest = (e: SubmitEvent) => {
    e.preventDefault();
    setFailure(null);
    errEmail.set(isEmail(email()) ? {} : { email: "Digite um e-mail válido, como voce@sualoja.com.br." });
    if (errEmail.any()) return focusFirstInvalid(formRequest);
    void sendLink();
  };

  const submitNew = async (e: SubmitEvent) => {
    e.preventDefault();
    setFailure(null);
    errPw.set(meetsPasswordRules(password()) ? {} : { new_password: "A senha precisa cumprir os três requisitos acima." });
    if (errPw.any() || !token) return focusFirstInvalid(formNew);
    setBusy(true);
    try {
      await confirmPasswordReset(token, password());
      setPassword("");
      show("done");
    } catch (err) {
      if (!(err instanceof ApiError)) throw err;
      if (err.status === 410) show("invalid");
      else if (err.status === 422 && err.problem?.errors?.length) {
        errPw.set(pickFieldErrors(["new_password"], err.fieldErrors));
        if (!errPw.any()) fail(err);
        focusFirstInvalid(formNew);
      } else fail(err);
    } finally {
      setBusy(false);
    }
  };

  onMount(() => {
    if (view() !== "request") document.querySelector<HTMLElement>("#conteudo h1")?.focus();
  });

  const failureAlert = () => (
    <Show when={failure()}>
      {(f) => (
        <Alert title={f().title}>
          <Show when={f().detail}>
            <span>{f().detail}</span>
          </Show>
        </Alert>
      )}
    </Show>
  );

  return (
    <AuthSplit
      panelLabel="Etapas da recuperação"
      panel={
        <>
          <div>
            <h2>Recupere o acesso em três passos.</h2>
            <Stepper steps={STEPS} current={stepNow()} />
          </div>
          <p class="panel-note">Não tem mais acesso ao e-mail? Fale com o atendimento, de segunda a sexta, das 8h às 18h.</p>
        </>
      }
    >
      <Switch>
        <Match when={view() === "request"}>
          <form class="form" ref={formRequest} novalidate onSubmit={submitRequest} aria-busy={busy() ? "true" : undefined}>
            <div>
              <h1 tabindex="-1">Recuperar senha</h1>
              <p class="lede">Informe o e-mail da sua conta. Enviamos um link para você criar uma senha nova.</p>
            </div>
            {failureAlert()}
            <Field
              label="E-mail"
              id="rec-email"
              name="email"
              type="email"
              autocomplete="email"
              inputmode="email"
              autocapitalize="none"
              spellcheck={false}
              maxLength={254}
              placeholder="voce@sualoja.com.br"
              icon="mail"
              value={email()}
              onInput={(e) => {
                setEmail(e.currentTarget.value);
                errEmail.clear("email");
              }}
              error={errEmail.get("email")}
            />
            <Button type="submit" size="lg" block loading={busy()}>
              {busy() ? "Enviando…" : "Enviar link"}
            </Button>
            <p class="split-foot">
              <A href="/entrar">Voltar para entrar</A>
            </p>
          </form>
        </Match>

        <Match when={view() === "sent"}>
          <div class="form">
            <div>
              <h1 tabindex="-1">Confira seu e-mail</h1>
              <p class="lede">
                Se houver uma conta com <b>{email().trim()}</b>, o link chega em alguns minutos. Ele vale por 30 minutos.
              </p>
            </div>
            {failureAlert()}
            <ul class="reqs reqs-col">
              <li>Olhe também a caixa de spam</li>
              <li>O link só funciona uma vez</li>
            </ul>
            <div class="actions actions-start">
              <Button variant="outline" loading={busy()} onClick={() => void sendLink(true)}>
                {busy() ? "Reenviando…" : "Reenviar"}
              </Button>
              <Button variant="outline" disabled={busy()} onClick={() => show("request")}>
                Usar outro e-mail
              </Button>
            </div>
          </div>
        </Match>

        <Match when={view() === "new"}>
          <form class="form" ref={formNew} novalidate onSubmit={submitNew} aria-busy={busy() ? "true" : undefined}>
            <div>
              <h1 tabindex="-1">Crie uma senha nova</h1>
              <p class="lede">Ela substitui a senha anterior assim que você salvar.</p>
            </div>
            {failureAlert()}
            <PasswordField
              label="Nova senha"
              name="new-password"
              autocomplete="new-password"
              maxLength={128}
              showRequirements
              value={password()}
              onInput={(e) => {
                setPassword(e.currentTarget.value);
                errPw.clear("new_password");
              }}
              error={errPw.get("new_password")}
            />
            <Button type="submit" size="lg" block loading={busy()}>
              {busy() ? "Salvando…" : "Salvar senha nova"}
            </Button>
          </form>
        </Match>

        <Match when={view() === "invalid"}>
          <div class="form">
            <span class="self-start">
              <Badge tone="warn">Link inválido</Badge>
            </span>
            <div>
              <h1 tabindex="-1">Este link não vale mais</h1>
              <p class="lede">Peça um link novo. Ele vale por 30 minutos e só pode ser usado uma vez.</p>
            </div>
            <Button size="lg" class="self-start" onClick={() => show("request")}>
              Pedir um link novo
            </Button>
          </div>
        </Match>

        <Match when={view() === "done"}>
          <div class="form">
            <span class="self-start">
              <Badge tone="ok">Senha alterada</Badge>
            </span>
            <div>
              <h1 tabindex="-1">Pronto, a senha nova já vale</h1>
              <p class="lede">Entre com o seu e-mail e a senha que acabou de criar.</p>
            </div>
            <A class="btn btn-primary btn-lg self-start" href="/entrar">
              Entrar
            </A>
          </div>
        </Match>
      </Switch>
    </AuthSplit>
  );
}

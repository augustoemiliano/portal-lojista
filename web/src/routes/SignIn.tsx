import { A, useNavigate } from "@solidjs/router";
import { createSignal, For, Show } from "solid-js";
import { login } from "../api/auth";
import { ApiError } from "../api/client";
import { PROBLEM } from "../api/types";
import { Button } from "../components/Button";
import { Field } from "../components/Field";
import { Icon } from "../components/Icon";
import { PasswordField } from "../components/PasswordField";
import { PRODUCT_NAME } from "../components/Logo";
import { Alert, AuthSplit } from "../layout/AuthLayout";
import { createFieldErrors, focusFirstInvalid, isEmail, pickFieldErrors } from "../lib/forms";
import { setSession } from "../lib/session";
import { usePageTitle } from "../lib/title";

const FIELDS = ["email", "password"] as const;
type FieldName = (typeof FIELDS)[number];

export function SignIn() {
  usePageTitle("Entrar");
  const navigate = useNavigate();
  const [email, setEmail] = createSignal("");
  const [password, setPassword] = createSignal("");
  const [remember, setRemember] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const [alert, setAlert] = createSignal<{ title: string; detail?: string | undefined; tone?: "warn" } | null>(null);
  const errors = createFieldErrors<FieldName>();
  let form!: HTMLFormElement;
  let passwordInput: HTMLInputElement | undefined;

  const onSubmit = async (e: SubmitEvent) => {
    e.preventDefault();
    setAlert(null);
    const local: Partial<Record<FieldName, string>> = {};
    if (!isEmail(email())) local.email = "Digite um e-mail válido, como voce@sualoja.com.br.";
    if (!password()) local.password = "Digite sua senha.";
    errors.set(local);
    if (errors.any()) return focusFirstInvalid(form);

    setBusy(true);
    try {
      const me = await login({ email: email().trim(), password: password(), remember_me: remember() });
      setSession(me);
      setPassword("");
      navigate("/inicio", { replace: true });
    } catch (err) {
      if (!(err instanceof ApiError)) throw err;
      handleError(err);
    } finally {
      setBusy(false);
    }
  };

  const handleError = (err: ApiError) => {
    const p = err.problem;
    if (err.isNetwork) {
      setAlert({ title: "Não foi possível conectar.", detail: "Confira sua internet e tente de novo." });
    } else if (err.status === 401 || p?.type === PROBLEM.invalidCredentials) {
      setAlert({ title: "E-mail ou senha incorretos. Confira os dois e tente de novo." });
      passwordInput?.focus();
      passwordInput?.select();
    } else if (err.status === 422 && p?.errors?.length) {
      errors.set(pickFieldErrors(FIELDS, err.fieldErrors));
      if (!errors.any()) setAlert({ title: p.title, detail: p.detail });
      focusFirstInvalid(form);
    } else if (p && err.status !== 503) {
      // merchant-not-active, rate-limited, csrf-failed: the core's own pt-BR message.
      setAlert({ title: p.title, detail: p.detail, ...(err.status === 403 ? { tone: "warn" as const } : {}) });
    } else if (err.status !== 503) {
      setAlert({ title: "Não foi possível entrar agora.", detail: "Tente de novo em alguns minutos." });
    }
  };

  return (
    <AuthSplit
      panelLabel="O que o portal mostra"
      panel={
        <div>
          <h2>Quanto entra na sua conta e em que dia.</h2>
          <p>O {PRODUCT_NAME} mostra cada parcela com a data de pagamento, a taxa cobrada e o valor líquido.</p>
          <ul class="panel-list">
            <For
              each={[
                "Agenda de recebíveis por dia e por parcela",
                "Taxa de cada venda, da tabela vigente na data",
                "Antecipação com o custo antes de confirmar",
              ]}
            >
              {(t) => (
                <li>
                  <Icon name="check" />
                  {t}
                </li>
              )}
            </For>
          </ul>
        </div>
      }
    >
      <div>
        <h1>Entrar no {PRODUCT_NAME}</h1>
        <p class="lede">Acompanhe suas vendas e saiba quanto recebe em cada dia.</p>
      </div>
      <form class="form" ref={form} novalidate onSubmit={onSubmit} aria-busy={busy() ? "true" : undefined}>
        <Show when={alert()}>
          {(a) => (
            <Alert title={a().title} tone={a().tone ?? "danger"}>
              <Show when={a().detail}>
                <span>{a().detail}</span>
              </Show>
            </Alert>
          )}
        </Show>
        <Field
          label="E-mail"
          id="entrar-email"
          name="email"
          type="email"
          autocomplete="username"
          inputmode="email"
          autocapitalize="none"
          spellcheck={false}
          maxLength={254}
          placeholder="voce@sualoja.com.br"
          icon="mail"
          value={email()}
          onInput={(e) => {
            setEmail(e.currentTarget.value);
            errors.clear("email");
          }}
          error={errors.get("email")}
        />
        <PasswordField
          label="Senha"
          id="entrar-senha"
          name="password"
          autocomplete="current-password"
          maxLength={128}
          ref={(el: HTMLInputElement) => (passwordInput = el)}
          value={password()}
          onInput={(e) => {
            setPassword(e.currentTarget.value);
            errors.clear("password");
          }}
          error={errors.get("password")}
          labelRow={(label) => (
            <div class="row-between">
              {label}
              <A class="link" href="/recuperar-senha">
                Esqueci minha senha
              </A>
            </div>
          )}
        />
        <label class="check">
          <input type="checkbox" checked={remember()} onChange={(e) => setRemember(e.currentTarget.checked)} />
          <span>Manter conectado neste dispositivo</span>
        </label>
        <Button type="submit" size="lg" block loading={busy()}>
          {busy() ? "Entrando…" : "Entrar"}
        </Button>
      </form>
      <p class="split-foot">
        Ainda não tem conta? <A href="/criar-conta">Criar conta</A>
      </p>
      <div class="legal">
        <span>
          <Icon name="shield" />
          Conexão segura
        </span>
        <span>
          <Icon name="help" />
          Atendimento de segunda a sexta, das 8h às 18h
        </span>
      </div>
    </AuthSplit>
  );
}

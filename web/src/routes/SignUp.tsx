import { A, useNavigate } from "@solidjs/router";
import { createSignal, createUniqueId, For, Match, Show, Switch } from "solid-js";
import { completeSignup, startSignup } from "../api/auth";
import { ApiError } from "../api/client";
import type { MonthlyCardVolume } from "../api/types";
import { Button } from "../components/Button";
import { Field } from "../components/Field";
import { meetsPasswordRules, PasswordField } from "../components/PasswordField";
import { Alert, AuthSplit, Stepper, type Step } from "../layout/AuthLayout";
import { createFieldErrors, focusFirstInvalid, isEmail, maskCnpj, onlyDigits, pickFieldErrors } from "../lib/forms";
import { usePageTitle } from "../lib/title";

export const SIGNUP_STEPS: Step[] = [
  { title: "Seus dados", text: "Nome, e-mail e senha de acesso." },
  { title: "Dados da loja", text: "CNPJ, nome e volume de vendas." },
  { title: "Análise do cadastro", text: "Resposta por e-mail em até 2 dias úteis." },
];

export function SignupPanel(props: { step: number }) {
  return (
    <>
      <div>
        <h2>Cadastre a loja em dois passos.</h2>
        <Stepper steps={SIGNUP_STEPS} current={props.step} />
      </div>
      <p class="panel-note">Dúvidas no cadastro? Atendimento de segunda a sexta, das 8h às 18h.</p>
    </>
  );
}

const VOLUMES: { value: MonthlyCardVolume; label: string }[] = [
  { value: "up_to_20k", label: "Até R$ 20 mil" },
  { value: "from_20k_to_50k", label: "R$ 20 a 50 mil" },
  { value: "from_50k_to_100k", label: "R$ 50 a 100 mil" },
  { value: "over_100k", label: "Mais de R$ 100 mil" },
];

const STEP1 = ["owner_name", "email", "password"] as const;
const STEP2 = ["cnpj", "store_name", "monthly_card_volume", "terms_accepted"] as const;
type Step1Field = (typeof STEP1)[number];
type Step2Field = (typeof STEP2)[number];

type Failure = { title: string; detail?: string | undefined } | null;

/** Sign-up in two steps: POST /v1/signups, then PUT /v1/signups/{id}/store. */
export function SignUp() {
  usePageTitle("Criar conta");
  const navigate = useNavigate();
  const uid = createUniqueId();
  const [step, setStep] = createSignal<1 | 2>(1);
  const [busy, setBusy] = createSignal(false);
  const [failure, setFailure] = createSignal<Failure>(null);

  // Step 1
  const [name, setName] = createSignal("");
  const [email, setEmail] = createSignal("");
  const [password, setPassword] = createSignal("");
  const e1 = createFieldErrors<Step1Field>();
  // The draft id authorises step 2. Memory only: a reload starts the sign-up again.
  const [signupId, setSignupId] = createSignal<string | null>(null);

  // Step 2
  const [cnpj, setCnpj] = createSignal("");
  const [store, setStore] = createSignal("");
  const [volume, setVolume] = createSignal<MonthlyCardVolume | null>(null);
  const [terms, setTerms] = createSignal(false);
  const e2 = createFieldErrors<Step2Field>();

  let form1!: HTMLFormElement;
  let form2!: HTMLFormElement;

  const goTo = (n: 1 | 2) => {
    setFailure(null);
    setStep(n);
    queueMicrotask(() => document.getElementById(n === 1 ? `cad-nome-${uid}` : `cad-cnpj-${uid}`)?.focus());
  };

  const showFailure = (err: ApiError) => {
    if (err.isNetwork) setFailure({ title: "Não foi possível conectar.", detail: "Confira sua internet e tente de novo." });
    else if (err.problem && err.status !== 503) setFailure({ title: err.problem.title, detail: err.problem.detail });
    else if (err.status !== 503) setFailure({ title: "Não foi possível continuar agora.", detail: "Tente de novo em alguns minutos." });
  };

  const submitStep1 = async (e: SubmitEvent) => {
    e.preventDefault();
    setFailure(null);
    const local: Partial<Record<Step1Field, string>> = {};
    if (name().trim().length < 3) local.owner_name = "Digite seu nome completo.";
    if (!isEmail(email())) local.email = "Digite um e-mail válido, como voce@sualoja.com.br.";
    if (!meetsPasswordRules(password())) local.password = "A senha precisa cumprir os três requisitos acima.";
    e1.set(local);
    if (e1.any()) return focusFirstInvalid(form1);

    setBusy(true);
    try {
      const draft = await startSignup({ owner_name: name().trim(), email: email().trim(), password: password() });
      setSignupId(draft.id);
      goTo(2);
    } catch (err) {
      if (!(err instanceof ApiError)) throw err;
      if (err.status === 422 && err.problem?.errors?.length) {
        e1.set(pickFieldErrors(STEP1, err.fieldErrors));
        if (!e1.any()) showFailure(err);
        focusFirstInvalid(form1);
      } else showFailure(err);
    } finally {
      setBusy(false);
    }
  };

  const submitStep2 = async (e: SubmitEvent) => {
    e.preventDefault();
    setFailure(null);
    const local: Partial<Record<Step2Field, string>> = {};
    if (onlyDigits(cnpj()).length !== 14) local.cnpj = "O CNPJ tem 14 números. Confira o que foi digitado.";
    if (store().trim().length < 2) local.store_name = "Digite o nome da loja.";
    if (!volume()) local.monthly_card_volume = "Escolha uma das faixas.";
    if (!terms()) local.terms_accepted = "Marque que aceita os termos para criar a conta.";
    e2.set(local);
    const id = signupId();
    const vol = volume();
    if (e2.any() || !id || !vol) return focusFirstInvalid(form2);

    setBusy(true);
    try {
      const done = await completeSignup(id, {
        cnpj: onlyDigits(cnpj()),
        store_name: store().trim(),
        monthly_card_volume: vol,
        terms_accepted: true,
      });
      setPassword("");
      navigate("/cadastro-em-analise", { replace: true, state: { email: done.email } });
    } catch (err) {
      if (!(err instanceof ApiError)) throw err;
      if (err.status === 404) {
        // The draft expired (24 h): step 1 has to be sent again.
        setSignupId(null);
        goTo(1);
        setFailure({ title: "O cadastro expirou.", detail: "Confira seus dados e continue de novo." });
      } else if (err.status === 422 && err.problem?.errors?.length) {
        e2.set(pickFieldErrors(STEP2, err.fieldErrors));
        if (!e2.any()) showFailure(err);
        focusFirstInvalid(form2);
      } else showFailure(err);
    } finally {
      setBusy(false);
    }
  };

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
    <AuthSplit panelLabel="Etapas do cadastro" panel={<SignupPanel step={step()} />}>
      <Switch>
        <Match when={step() === 1}>
          <form class="form" ref={form1} novalidate onSubmit={submitStep1} aria-busy={busy() ? "true" : undefined}>
            <div>
              <p class="step">Passo 1 de 2</p>
              <h1>Criar conta</h1>
              <p class="lede">Comece pelos seus dados de acesso.</p>
            </div>
            {failureAlert()}
            <Field
              label="Seu nome"
              id={`cad-nome-${uid}`}
              name="name"
              autocomplete="name"
              maxLength={120}
              placeholder="Carla Mendes"
              value={name()}
              onInput={(e) => {
                setName(e.currentTarget.value);
                e1.clear("owner_name");
              }}
              error={e1.get("owner_name")}
            />
            <Field
              label="E-mail"
              name="email"
              type="email"
              autocomplete="email"
              inputmode="email"
              autocapitalize="none"
              spellcheck={false}
              maxLength={254}
              placeholder="voce@sualoja.com.br"
              value={email()}
              onInput={(e) => {
                setEmail(e.currentTarget.value);
                e1.clear("email");
              }}
              error={e1.get("email")}
            />
            <PasswordField
              label="Senha"
              name="new-password"
              autocomplete="new-password"
              maxLength={128}
              showRequirements
              value={password()}
              onInput={(e) => {
                setPassword(e.currentTarget.value);
                e1.clear("password");
              }}
              error={e1.get("password")}
            />
            <Button type="submit" size="lg" block loading={busy()}>
              {busy() ? "Continuando…" : "Continuar"}
            </Button>
            <p class="split-foot">
              Já tem conta? <A href="/entrar">Entrar</A>
            </p>
          </form>
        </Match>
        <Match when={step() === 2}>
          <form class="form" ref={form2} novalidate onSubmit={submitStep2} aria-busy={busy() ? "true" : undefined}>
            <div>
              <p class="step">Passo 2 de 2</p>
              <h1>Dados da loja</h1>
              <p class="lede">Usamos estes dados para analisar o cadastro.</p>
            </div>
            {failureAlert()}
            <Field
              label="CNPJ"
              id={`cad-cnpj-${uid}`}
              name="cnpj"
              class="num"
              inputmode="numeric"
              autocomplete="off"
              placeholder="00.000.000/0000-00"
              maxLength={18}
              value={cnpj()}
              onInput={(e) => {
                const masked = maskCnpj(e.currentTarget.value);
                e.currentTarget.value = masked;
                setCnpj(masked);
                e2.clear("cnpj");
              }}
              error={e2.get("cnpj")}
            />
            <Field
              label="Nome da loja"
              name="organization"
              autocomplete="organization"
              maxLength={120}
              placeholder="Ateliê Carla"
              value={store()}
              onInput={(e) => {
                setStore(e.currentTarget.value);
                e2.clear("store_name");
              }}
              error={e2.get("store_name")}
            />
            <div
              class="field"
              role="radiogroup"
              aria-labelledby={`cad-fat-${uid}`}
              aria-describedby={e2.get("monthly_card_volume") ? `cad-fat-err-${uid}` : undefined}
            >
              <span class="label" id={`cad-fat-${uid}`}>
                Vendas no cartão por mês
              </span>
              <div class="opts" aria-invalid={e2.get("monthly_card_volume") ? "true" : undefined}>
                <For each={VOLUMES}>
                  {(v) => (
                    <label>
                      <input
                        type="radio"
                        name={`volume-${uid}`}
                        value={v.value}
                        checked={volume() === v.value}
                        aria-invalid={e2.get("monthly_card_volume") ? "true" : undefined}
                        onChange={() => {
                          setVolume(() => v.value);
                          e2.clear("monthly_card_volume");
                        }}
                      />
                      <span>{v.label}</span>
                    </label>
                  )}
                </For>
              </div>
              <Show when={e2.get("monthly_card_volume")}>
                <span class="err" id={`cad-fat-err-${uid}`}>
                  {e2.get("monthly_card_volume")}
                </span>
              </Show>
            </div>
            <div class="field">
              <label class="check">
                <input
                  type="checkbox"
                  checked={terms()}
                  aria-invalid={e2.get("terms_accepted") ? "true" : undefined}
                  aria-describedby={e2.get("terms_accepted") ? `cad-termos-err-${uid}` : undefined}
                  onChange={(e) => {
                    setTerms(e.currentTarget.checked);
                    e2.clear("terms_accepted");
                  }}
                />
                <span>Li e aceito os termos de uso e a política de privacidade.</span>
              </label>
              <span class="muted check-note">
                Leia os <A href="/termos">termos de uso</A> e a <A href="/privacidade">política de privacidade</A>.
              </span>
              <Show when={e2.get("terms_accepted")}>
                <span class="err" id={`cad-termos-err-${uid}`}>
                  {e2.get("terms_accepted")}
                </span>
              </Show>
            </div>
            <div class="actions">
              <Button variant="outline" size="lg" disabled={busy()} onClick={() => goTo(1)}>
                Voltar
              </Button>
              <Button type="submit" size="lg" loading={busy()}>
                {busy() ? "Criando conta…" : "Criar conta"}
              </Button>
            </div>
          </form>
        </Match>
      </Switch>
    </AuthSplit>
  );
}

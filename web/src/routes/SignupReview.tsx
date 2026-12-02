import { A, useLocation } from "@solidjs/router";
import { onMount } from "solid-js";
import { Badge } from "../components/Badge";
import { AuthSplit } from "../layout/AuthLayout";
import { usePageTitle } from "../lib/title";
import { SignupPanel } from "./SignUp";

/** Shown after step 2. The e-mail comes from the core's answer, passed in history state (never in the URL). */
export function SignupReview() {
  usePageTitle("Cadastro em análise");
  const location = useLocation<{ email?: string }>();
  const email = () => location.state?.email ?? "seu e-mail";
  let heading!: HTMLHeadingElement;
  onMount(() => heading.focus());

  return (
    <AuthSplit panelLabel="Etapas do cadastro" panel={<SignupPanel step={3} />}>
      <div class="form">
        <span class="self-start">
          <Badge tone="warn">Cadastro em análise</Badge>
        </span>
        <div>
          <h1 ref={heading} tabindex="-1">
            Recebemos o cadastro da sua loja
          </h1>
          <p class="lede">
            Avisamos em <b>{email()}</b> quando a análise terminar. O prazo é de até 2 dias úteis.
          </p>
        </div>
        <ol class="next">
          <li>
            <b>Conferimos os dados da loja</b>
            <span>CNPJ e nome informados no cadastro.</span>
          </li>
          <li>
            <b>Definimos as taxas com você</b>
            <span>Por bandeira, débito, crédito à vista e parcelado.</span>
          </li>
          <li>
            <b>Você entra no portal</b>
            <span>Com o e-mail e a senha que acabou de criar.</span>
          </li>
        </ol>
        <A class="btn btn-outline btn-lg self-start" href="/entrar">
          Voltar para entrar
        </A>
      </div>
    </AuthSplit>
  );
}

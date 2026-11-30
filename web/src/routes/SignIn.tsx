import { A } from "@solidjs/router";
import { Block } from "../components/Block";
import { EmptyState } from "../components/EmptyState";
import { LogoMark, PRODUCT_NAME } from "../components/Logo";
import { usePageTitle } from "../lib/title";

export function SignIn() {
  usePageTitle("Entrar");
  return (
    <main id="conteudo" class="solo gutter" tabindex="-1">
      <span class="brandline">
        <span class="logo logo-lg">
          <LogoMark />
        </span>
        <span class="pname">{PRODUCT_NAME}</span>
      </span>
      <div>
        <h1>Entrar no {PRODUCT_NAME}</h1>
        <p>Acompanhe suas vendas e saiba quanto recebe em cada dia.</p>
      </div>
      <Block label="Entrar" padded={false}>
        <EmptyState
          icon="tools"
          title="Em construção"
          description="O formulário de entrada ainda não foi desenvolvido."
          action={
            <A class="btn btn-outline" href="/inicio">
              Ver o portal
            </A>
          }
        />
      </Block>
    </main>
  );
}

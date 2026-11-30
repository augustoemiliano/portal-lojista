import { A } from "@solidjs/router";
import { LogoMark, PRODUCT_NAME } from "../components/Logo";
import { usePageTitle } from "../lib/title";

export function NotFound() {
  usePageTitle("Página não encontrada");
  return (
    <main id="conteudo" class="solo gutter" tabindex="-1">
      <A class="logo logo-lg" href="/inicio" aria-label={`${PRODUCT_NAME}, início`}>
        <LogoMark />
      </A>
      <div>
        <p class="muted num">404</p>
        <h1>Página não encontrada</h1>
      </div>
      <p>O endereço pode ter mudado ou estar digitado errado.</p>
      <A class="btn btn-primary" href="/inicio">
        Ir para o início
      </A>
    </main>
  );
}

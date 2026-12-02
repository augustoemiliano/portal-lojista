import { A, useLocation, useNavigate } from "@solidjs/router";
import { createSignal } from "solid-js";
import { getMe } from "../api/auth";
import { ApiError } from "../api/client";
import { Badge } from "../components/Badge";
import { Button } from "../components/Button";
import { StatusPage } from "../layout/AuthLayout";
import { usePageTitle } from "../lib/title";

export function NotFound() {
  usePageTitle("Página não encontrada");
  return (
    <StatusPage
      badge={<Badge>Página não encontrada</Badge>}
      title="Esta página não existe"
      actions={
        <>
          <A class="btn btn-primary" href="/inicio">
            Ir para o início
          </A>
          <A class="btn btn-outline" href="/entrar">
            Entrar
          </A>
        </>
      }
    >
      <p>O endereço pode ter sido digitado errado ou a página mudou de lugar.</p>
    </StatusPage>
  );
}

export function SessionExpired() {
  usePageTitle("Sessão expirada");
  return (
    <StatusPage
      badge={<Badge tone="warn">Sessão expirada</Badge>}
      title="Sua sessão terminou"
      actions={
        <A class="btn btn-primary" href="/entrar">
          Entrar de novo
        </A>
      }
    >
      <p>Por segurança, o portal encerra a sessão depois de um tempo sem uso. Nada do que você viu foi alterado.</p>
    </StatusPage>
  );
}

/** Only same-app paths: "/x" yes; "//host", "/\host" or absolute URLs fall back to the home page. */
export function safeReturnPath(from: unknown): string {
  return typeof from === "string" && /^\/(?![/\\])/.test(from) ? from : "/inicio";
}

const CONTACT ="Se continuar assim, fale com o atendimento: de segunda a sexta, das 8h às 18h.";

/**
 * "Fora do ar": the core answered 503, or something broke while showing a page.
 * "Tentar de novo" asks the core again and goes back to where the user was.
 */
export function ServiceDown(props: { onRetry?: () => void }) {
  usePageTitle("Fora do ar");
  const navigate = useNavigate();
  const location = useLocation<{ from?: string }>();
  const [busy, setBusy] = createSignal(false);
  const [message, setMessage] = createSignal(CONTACT);

  const retry = async () => {
    setBusy(true);
    try {
      await getMe();
      back();
    } catch (err) {
      if (err instanceof ApiError && err.status === 401) back();
      else setMessage(`Ainda fora do ar. ${CONTACT}`);
    } finally {
      setBusy(false);
    }
  };

  const back = () => {
    if (props.onRetry) props.onRetry();
    else navigate(safeReturnPath(location.state?.from), { replace: true });
  };

  return (
    <StatusPage
      badge={<Badge tone="warn">Serviço indisponível</Badge>}
      title="O portal está fora do ar"
      actions={
        <Button loading={busy()} onClick={() => void retry()}>
          {busy() ? "Tentando…" : "Tentar de novo"}
        </Button>
      }
      foot={
        <p class="contact" aria-live="polite">
          {message()}
        </p>
      }
    >
      <p>
        O problema é nosso, não da sua loja. Suas vendas e seus recebimentos continuam acontecendo normalmente; só a
        consulta está indisponível.
      </p>
    </StatusPage>
  );
}

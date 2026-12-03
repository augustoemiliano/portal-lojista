import { Navigate, Route, Router, useLocation, useNavigate } from "@solidjs/router";
import { ErrorBoundary, lazy, type JSX } from "solid-js";
import { setApiHandlers } from "./api/client";
import { ToastRegion } from "./components/Toast";
import { AppShell } from "./layout/AppShell";
import { me, setSession } from "./lib/session";
import { RecoverPassword } from "./routes/RecoverPassword";
import { SignIn } from "./routes/SignIn";
import { SignUp } from "./routes/SignUp";
import { SignupReview } from "./routes/SignupReview";
import { NotFound, ServiceDown, SessionExpired } from "./routes/StatusPages";
import { Home } from "./routes/Home";
import { Receivables } from "./routes/Receivables";
import { SaleDetail } from "./routes/SaleDetail";
import { Sales } from "./routes/Sales";
import { LOJISTA_SCREENS, UnderConstruction } from "./routes/UnderConstruction";

// Dev-only: the import sits behind import.meta.env.DEV, so production builds drop the page.
const ComponentsPage = import.meta.env.DEV
  ? lazy(() => import("./routes/ComponentsPage").then((m) => ({ default: m.ComponentsPage })))
  : null;

const STATUS_PATHS = new Set(["/fora-do-ar", "/sessao-expirada"]);

function Root(props: { children?: JSX.Element }) {
  const navigate = useNavigate();
  const location = useLocation();

  // What the core's answers mean for navigation (contract: "401 means only no session /
  // session expired"; "503: the portal shows the fora do ar page").
  setApiHandlers({
    unauthorized: () => {
      const hadSession = me() !== null;
      setSession(null);
      navigate(hadSession ? "/sessao-expirada" : "/entrar", { replace: true });
    },
    unavailable: () => {
      if (STATUS_PATHS.has(location.pathname)) return;
      navigate("/fora-do-ar", { state: { from: location.pathname } });
    },
  });

  return (
    <>
      <a
        class="skip-link"
        href="#conteudo"
        onClick={(e) => {
          // The router handles in-page links as navigation; move focus ourselves.
          e.preventDefault();
          document.getElementById("conteudo")?.focus();
        }}
      >
        Pular para o conteúdo
      </a>
      <ErrorBoundary
        fallback={(err, reset) => {
          if (import.meta.env.DEV) console.error(err);
          return <ServiceDown onRetry={reset} />;
        }}
      >
        {props.children}
      </ErrorBoundary>
      <ToastRegion />
    </>
  );
}

const Placeholder = (title: string, lede: string) => () => (
  <main id="conteudo" class="solo gutter" tabindex="-1">
    <UnderConstruction title={title} lede={lede} />
  </main>
);

export function App() {
  return (
    <Router root={Root}>
      <Route path="/" component={() => <Navigate href="/entrar" />} />
      <Route path="/entrar" component={SignIn} />
      <Route path="/criar-conta" component={SignUp} />
      <Route path="/cadastro-em-analise" component={SignupReview} />
      <Route path="/recuperar-senha" component={RecoverPassword} />
      <Route path="/sessao-expirada" component={SessionExpired} />
      <Route path="/fora-do-ar" component={() => <ServiceDown />} />
      <Route path="/termos" component={Placeholder("Termos de uso", "O texto dos termos de uso ainda não foi publicado.")} />
      <Route
        path="/privacidade"
        component={Placeholder("Política de privacidade", "O texto da política de privacidade ainda não foi publicado.")}
      />
      <Route component={AppShell}>
        <Route path="/inicio" component={Home} />
        <Route path="/agenda" component={Receivables} />
        <Route path="/vendas" component={Sales} />
        <Route path="/vendas/:id" component={SaleDetail} />
        {LOJISTA_SCREENS.map((s) => (
          <Route path={s.path} component={() => <UnderConstruction title={s.title} lede={s.lede} />} />
        ))}
        {ComponentsPage ? <Route path="/componentes" component={ComponentsPage} /> : null}
      </Route>
      <Route path="*404" component={NotFound} />
    </Router>
  );
}

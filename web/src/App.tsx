import { Navigate, Route, Router } from "@solidjs/router";
import { lazy, type JSX } from "solid-js";
import { ToastRegion } from "./components/Toast";
import { AppShell } from "./layout/AppShell";
import { NotFound } from "./routes/NotFound";
import { SignIn } from "./routes/SignIn";
import { LOJISTA_SCREENS, UnderConstruction } from "./routes/UnderConstruction";

// Dev-only: the import sits behind import.meta.env.DEV, so production builds drop the page.
const ComponentsPage = import.meta.env.DEV
  ? lazy(() => import("./routes/ComponentsPage").then((m) => ({ default: m.ComponentsPage })))
  : null;

function Root(props: { children?: JSX.Element }) {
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
      {props.children}
      <ToastRegion />
    </>
  );
}

export function App() {
  return (
    <Router root={Root}>
      <Route path="/" component={() => <Navigate href="/entrar" />} />
      <Route path="/entrar" component={SignIn} />
      <Route component={AppShell}>
        {LOJISTA_SCREENS.map((s) => (
          <Route path={s.path} component={() => <UnderConstruction title={s.title} lede={s.lede} />} />
        ))}
        {ComponentsPage ? <Route path="/componentes" component={ComponentsPage} /> : null}
      </Route>
      <Route path="*404" component={NotFound} />
    </Router>
  );
}

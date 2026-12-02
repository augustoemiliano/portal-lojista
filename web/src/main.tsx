import { render } from "solid-js/web";
import { App } from "./App";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/components.css";
import "./styles/layout.css";
import "./styles/auth.css";
import "./styles/portal.css";

const root = document.getElementById("root");
if (!root) throw new Error("Missing #root element");
render(() => <App />, root);

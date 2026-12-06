import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import favicon from "../../assets/brand/favicon.svg";
import { App } from "./App";
import "./styles.css";

const container = document.getElementById("root");
if (!container) {
  throw new Error("Writwell root element is missing.");
}

const icon = document.createElement("link");
icon.rel = "icon";
icon.type = "image/svg+xml";
icon.href = favicon;
document.head.append(icon);

createRoot(container).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

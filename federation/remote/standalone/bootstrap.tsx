import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { MockHost } from "./mock-host";
import "./standalone.css";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <MockHost />
  </StrictMode>,
);

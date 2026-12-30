import { createRoot } from "react-dom/client";
import { App } from "./app";
import "./i18n";
import "./style.css";

createRoot(document.getElementById("root")!).render(<App />);

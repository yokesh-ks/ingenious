import { RouterProvider } from "@tanstack/react-router";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { HostProvider, LiveProvider } from "./host";
import { initialLanguage, setLanguage } from "./i18n";
import { PlatformProvider } from "./platform";
import { makeRouter } from "./router";
import "./styles/globals.css";

const root = document.getElementById("root");
if (!root) throw new Error("#root element not found");

const router = makeRouter();
await setLanguage(initialLanguage(), false);

createRoot(root).render(
  <StrictMode>
    <PlatformProvider>
      <HostProvider>
        <LiveProvider>
          <RouterProvider router={router} />
        </LiveProvider>
      </HostProvider>
    </PlatformProvider>
  </StrictMode>,
);

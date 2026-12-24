import { RouterProvider } from "@tanstack/react-router";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { HostProvider, LiveProvider } from "./host";
import { makeRouter } from "./router";
import "./styles/globals.css";

const root = document.getElementById("root");
if (!root) throw new Error("#root element not found");

const router = makeRouter();

createRoot(root).render(
  <StrictMode>
    <HostProvider>
      <LiveProvider>
        <RouterProvider router={router} />
      </LiveProvider>
    </HostProvider>
  </StrictMode>,
);

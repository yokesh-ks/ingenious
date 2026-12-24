import { createMemoryHistory, RouterProvider } from "@tanstack/react-router";
import { render } from "@testing-library/react";
import { EventSocket, HostProvider, LiveProvider } from "@/host";
import { fakePlatform, PlatformProvider } from "@/platform";
import { makeRouter } from "@/router";
import { fakeHost } from "./fake-host";
import { FakeSocket } from "./fake-socket";

/** Renders the whole app at `path` against a fake host and socket, as main.tsx does. */
export function renderApp(path: string, routes: Parameters<typeof fakeHost>[0] = {}) {
  const host = fakeHost(routes);
  const platform = fakePlatform();
  const socket = new EventSocket({
    url: "ws://h/ws",
    open: FakeSocket.open,
    backoff: () => 0,
    batchMs: 0,
  });
  const router = makeRouter(createMemoryHistory({ initialEntries: [path] }));
  render(
    <PlatformProvider platform={platform.platform}>
      <HostProvider client={host.client()}>
        <LiveProvider socket={socket}>
          <RouterProvider router={router} />
        </LiveProvider>
      </HostProvider>
    </PlatformProvider>,
  );
  return { host, router, platform };
}

import {
  createRootRoute,
  createRoute,
  createRouter,
  createMemoryHistory,
  Outlet,
} from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { Sidebar } from "./components/Sidebar";
import { MODULES, type ModuleId } from "./modules";
import { Dashboard } from "./pages/Dashboard";
import { ModulePage } from "./pages/ModulePage";
import { SettingsPage } from "./pages/SettingsPage";

function Shell() {
  const { t } = useTranslation();
  return (
    <div className="flex h-full">
      <a
        href="#conteudo"
        className="sr-only focus:not-sr-only focus:absolute focus:left-2 focus:top-2 focus:z-10 focus:rounded-md focus:bg-accent focus:px-3 focus:py-2 focus:text-accent-fg"
      >
        {t("nav.skip")}
      </a>
      <Sidebar />
      <main id="conteudo" tabIndex={-1} className="flex-1 overflow-auto p-8 outline-none">
        <div className="mx-auto max-w-3xl">
          <Outlet />
        </div>
      </main>
    </div>
  );
}

const rootRoute = createRootRoute({ component: Shell });

const dashboardRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/",
  component: Dashboard,
});

const moduleRoutes = MODULES.filter((m) => m.id !== "dashboard").map((m) =>
  createRoute({
    getParentRoute: () => rootRoute,
    path: m.path,
    component: () => <ModulePage id={m.id as ModuleId} />,
  }),
);

const settingsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/settings",
  component: SettingsPage,
});

const routeTree = rootRoute.addChildren([dashboardRoute, ...moduleRoutes, settingsRoute]);

/** Histórico em memória: o app não tem barra de endereços e o WebView não deve ficar com URLs. */
export const router = createRouter({
  routeTree,
  history: createMemoryHistory({ initialEntries: ["/"] }),
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}

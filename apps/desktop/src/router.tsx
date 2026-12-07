import {
  createRootRoute,
  createRoute,
  createRouter,
  createMemoryHistory,
  Outlet,
  useRouterState,
} from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { Sidebar } from "./components/Sidebar";
import { MODULES, type ModuleId } from "./modules";
import { ToastProvider } from "./components/ui/Toast";
import { TooltipProvider } from "./components/ui/Tooltip";
import { AppsPage } from "./pages/AppsPage";
import { Dashboard } from "./pages/Dashboard";
import { Gallery } from "./pages/Gallery";
import { MemoryPage } from "./pages/MemoryPage";
import { ModulePage } from "./pages/ModulePage";
import { ToolsPage } from "./pages/ToolsPage";
import { PerformancePage } from "./pages/PerformancePage";
import { SettingsPage } from "./pages/SettingsPage";
import { StartupPage } from "./pages/StartupPage";
import { StoragePage } from "./pages/StoragePage";

/** Barra superior com o nome da tela atual. */
function PageHeader() {
  const { t } = useTranslation();
  const path = useRouterState({ select: (s) => s.location.pathname });
  const module = MODULES.find((m) => m.path === path);
  const title = module
    ? t(`modules.${module.id}.name`)
    : path === "/settings"
      ? t("settings.title")
      : t("gallery.title");
  return (
    <header className="flex h-14 shrink-0 items-center border-b border-border px-8 text-sm">
      {title}
    </header>
  );
}

function Shell() {
  const { t } = useTranslation();
  return (
    <TooltipProvider delayDuration={300}>
      <ToastProvider>
        <div className="flex h-full">
          <a
            href="#conteudo"
            className="sr-only focus:not-sr-only focus:absolute focus:left-2 focus:top-2 focus:z-10 focus:rounded-md focus:bg-accent focus:px-3 focus:py-2 focus:text-accent-fg"
          >
            {t("nav.skip")}
          </a>
          <Sidebar />
          <div className="flex min-w-0 flex-1 flex-col">
            <PageHeader />
            <main id="conteudo" tabIndex={-1} className="flex-1 overflow-auto p-8 outline-none">
              <div className="mx-auto max-w-5xl">
                <Outlet />
              </div>
            </main>
          </div>
        </div>
      </ToastProvider>
    </TooltipProvider>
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
    component:
      m.id === "performance"
        ? PerformancePage
        : m.id === "memory"
          ? MemoryPage
          : m.id === "storage"
            ? StoragePage
            : m.id === "startup"
              ? StartupPage
              : m.id === "apps"
                ? AppsPage
                : m.id === "tools"
                  ? ToolsPage
                  : () => <ModulePage id={m.id as ModuleId} />,
  }),
);

const settingsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/settings",
  component: SettingsPage,
});

const galleryRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/componentes",
  component: Gallery,
});

const routeTree = rootRoute.addChildren([
  dashboardRoute,
  ...moduleRoutes,
  settingsRoute,
  galleryRoute,
]);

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

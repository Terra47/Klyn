import {
  createRootRoute,
  createRoute,
  createRouter,
  createMemoryHistory,
  Outlet,
} from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { TopNav } from "./components/TopNav";
import { MODULES } from "./modules";
import { Intro } from "./components/Intro";
import { BackgroundGuard } from "./components/BackgroundGuard";
import { SnapshotProvider } from "./lib/snapshot";
import { AlertNotifier } from "./components/AlertNotifier";
import { BgAlertNotifier } from "./components/BgAlertNotifier";
import { ScanActivity } from "./components/ScanActivity";
import { TemperatureProvider } from "./lib/temperature";
import { ToastProvider } from "./components/ui/Toast";
import { TooltipProvider } from "./components/ui/Tooltip";
import { AppsPage } from "./pages/AppsPage";
import { Dashboard } from "./pages/Dashboard";
import { Gallery } from "./pages/Gallery";
import { MemoryPage } from "./pages/MemoryPage";
import { ToolsPage } from "./pages/ToolsPage";
import { PerformancePage } from "./pages/PerformancePage";
import { SettingsPage } from "./pages/SettingsPage";
import { StartupPage } from "./pages/StartupPage";
import { StoragePage } from "./pages/StoragePage";

function Shell() {
  const { t } = useTranslation();
  return (
    <TooltipProvider delayDuration={300}>
      <ToastProvider>
        <SnapshotProvider>
          <TemperatureProvider>
            <div className="flex h-full flex-col">
              <a
                href="#conteudo"
                className="sr-only focus:not-sr-only focus:absolute focus:left-2 focus:top-2 focus:z-10 focus:rounded-md focus:bg-accent focus:px-3 focus:py-2 focus:text-accent-fg"
              >
                {t("nav.skip")}
              </a>
              <TopNav />
              <main
                id="conteudo"
                tabIndex={-1}
                className="relative min-h-0 flex-1 overflow-auto outline-none"
              >
                <div className="mx-auto max-w-6xl px-8 py-10">
                  <Outlet />
                </div>
              </main>
              <ScanActivity />
              <AlertNotifier />
              <BgAlertNotifier />
              <Intro />
              <BackgroundGuard />
            </div>
          </TemperatureProvider>
        </SnapshotProvider>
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
                : ToolsPage,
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

import {
  Activity,
  AppWindow,
  Cloud,
  Cpu,
  HardDrive,
  LayoutDashboard,
  MemoryStick,
  Settings,
  Wrench,
  type LucideIcon,
} from "lucide-react";

export type ModuleId =
  "dashboard" | "performance" | "memory" | "storage" | "startup" | "apps" | "tools" | "cloud";

export type ModuleInfo = {
  id: ModuleId;
  path: string;
  icon: LucideIcon;
  /** Fase do guia em que o módulo ganha dados reais. */
  phase: number;
};

/** Módulos A–H do guia (seção 9), na ordem da barra lateral. */
export const MODULES: readonly ModuleInfo[] = [
  { id: "dashboard", path: "/", icon: LayoutDashboard, phase: 4 },
  { id: "performance", path: "/performance", icon: Activity, phase: 4 },
  { id: "memory", path: "/memory", icon: MemoryStick, phase: 5 },
  { id: "storage", path: "/storage", icon: HardDrive, phase: 6 },
  { id: "startup", path: "/startup", icon: Cpu, phase: 7 },
  { id: "apps", path: "/apps", icon: AppWindow, phase: 7 },
  { id: "tools", path: "/tools", icon: Wrench, phase: 8 },
  { id: "cloud", path: "/cloud", icon: Cloud, phase: 9 },
];

export const SETTINGS = { id: "settings", path: "/settings", icon: Settings } as const;

/** Texts that change on Linux. They override `en.ts` only when the system is Linux. */
export const linuxEn = {
  gpuProcesses: {
    footnote:
      "Comes from the kernel graphics information of each process (DRM fdinfo), the same source used by nvtop. GPU is the busiest engine of the process. Drivers that do not publish it, such as the proprietary NVIDIA driver, do not appear. A hyphen (-) means not reported; it does not mean zero.",
  },

  performance: {
    protectedWhy:
      "Essential system process. Ending it could crash the computer, so Klyn does not offer this.",
    reasons: {
      CriticalProcess: "critical system process",
      ShellProcess: "part of the desktop environment",
    },
    failures: { AccessDenied: "The system denied access; it may need administrator rights." },
    denied: "The system denied access to this value",
    criterion:
      'Flag: process with resident memory (RSS) of {{limit}} or more. That is the only criterion; it does not mean the process has a problem. Per-process memory and CPU come from /proc (CPU: processor time used since the previous reading, divided by elapsed time and by the cores; 100% = all cores). "Apps" hides system and desktop processes. "Group by app" joins processes of the same executable and adds up memory, CPU and threads.',
  },
  services: {
    sessionGroup:
      "{{count}} instances of the same service template (they are not separate services to manage)",
    intro:
      "systemd services and each one's start type. Klyn keeps the previous state so you can go back.",
    confirmBody:
      "The system will ask for administrator authorization (polkit). The current state is kept.",
    confirmStrong:
      "Klyn does not know this service ({{reason}}). Disabling something the system or a program uses can cause failures. The system will ask for administrator authorization.",
    uac: "Changing services needs administrator authorization: the system shows a prompt (polkit) for each change. Essential services are blocked.",
    reason: { ProtectedService: "Essential system service: Klyn does not change it." },
  },
  gameReport: {
    enableHelp:
      'Off by default. A session starts when an app from the "Focus apps" list is open or, on X11, when a window fills the screen. On Wayland there is no standard way to detect full screen, so only the "Focus apps" list works. It only becomes a report if it lasts 2 minutes or more. Reports stay on this computer only.',
  },
  tools: {
    intro: "Diagnostic tools. Each one only runs when you ask and shows what the system reports.",
  },
  hardware: {
    intro:
      "Description of the computer as the kernel and firmware report it (/proc, /sys and DMI). Read-only.",
    loading: "Asking the system…",
    note: "Data comes from what the kernel and the manufacturer record; fields the system does not report show as a hyphen (-).",
  },
  events: {
    intro:
      "Reads the systemd journal and groups errors and critical events from the last 7 days. Read-only; never clears or changes the journal. Unless you are in the adm or systemd-journal group, the system only returns your own user's messages.",
    footnote:
      "Shows at most 200 events per level. Many journal errors are common and harmless; a hint appears only for cases Klyn recognises with certainty.",
    hint: {
      BlueScreen: "The kernel recorded a serious system failure.",
      ServiceFailed: "A systemd service failed to start or stopped suddenly.",
    },
  },
  battery: {
    intro: "Shows battery charge and wear as the kernel reports it. Read-only; changes nothing.",
  },
  report: { saved: "File {{name}} generated. It is in the downloads folder." },
  bottleneck: {
    disk: "The system disk ({{mount}}) has only {{free}} % free; below 10 % the system and programs slow down.",
  },
  autoClean: {
    intro:
      "Schedules the system to clean some folders now and then, while Klyn is closed. It comes off. It only touches the folders you tick below and items that have sat untouched for a while.",
    unsupported: "Automatic cleanup is not available on this system.",
    rules:
      "Items go to Klyn's quarantine (or the Trash, if that is what you chose in Settings) and are never deleted for good. If the computer is off at that time, the cleanup runs when it starts. The task is a systemd timer for your user only, with no administrator permission.",
    taskMissing:
      "Cleanup is on, but the systemd timer was not found (someone may have deleted it). Click Save to recreate it.",
  },
  search: {
    intro:
      "Searches by name, type, size and age. Searching only reads. To delete, you tick the files, see the list and confirm; the destination (quarantine, Trash or delete for good) comes from Settings.",
    blocked: { personal: "personal folder: delete it from the file manager" },
  },
  diskHealth: {
    intro:
      "Shows what the system can read from each disk. Read-only; changes nothing on the disk. The SMART table needs privileged access: Klyn only reads it when you ask, with your password.",
    readSmart: "Read SMART with administrator permission",
    readingSmart: "Reading...",
    readSmartHint:
      "The system will ask for your password once. Reading only queries the disks and changes nothing.",
    readSmartError: "Could not read SMART: {{reason}}",
    summaryState: "The system reports: {{state}}",
    none: "The system did not list any physical disk.",
    smartNote: {
      needsAdmin:
        "The SMART table needs privileged access to the disk. Use the button above to read it with your authorization.",
      noTool:
        "The SMART table is read by the smartctl program, which is not installed (smartmontools package).",
      notAta: "NVMe and USB disks have no classic SMART table.",
      unreadable: "The system did not hand over this disk's SMART table.",
    },
  },
  apps: {
    leftoversNone:
      "I found no folders tied to this program in your home folder. That does not guarantee nothing is left elsewhere.",
    intro: "Programs installed on this computer (system packages, Flatpak and Snap).",
    confirmBody:
      "Klyn will ask the package manager to remove the program. The system may ask for administrator authorization (polkit).",
    reasons: { ProtectedApp: "a component that the system, drivers or Klyn itself depend on" },
    failures: { AccessDenied: "the system denied access" },
  },
  cleanBoot: {
    intro:
      "Items of your user that open with the session. Nothing is checked: pick what does not need to open at sign-in. You can undo with the button below or with each item's switch.",
    undone: "{{count}} items will start with the session again.",
  },
  startup: {
    intro: "What starts with the session and where each item is registered.",
    impactNote:
      "Measured now on this program's running processes: memory in use and CPU time since they started. It is not a prediction of the cost at startup.",
    help: "Klyn enables and disables XDG autostart items for your user and for all users (all-users items ask for administrator rights), plus systemd user units. Nothing is deleted and you can reverse it here.",
    cannotToggle: "System item: Klyn does not change it.",
    needsAdminNote: "Changing this item opens the system authorization prompt (polkit).",
    heavyNote:
      "In use now: 200 MiB or more of memory, or 30 s or more of CPU. It can slow down session start; disabling it here only stops it from opening at the next sign-in.",
    nowEnabled: "{{name}} will start with the session.",
    nowDisabled: "{{name}} will no longer start with the session.",
  },
  memory: {
    ringWhy:
      "The system did not report total and available memory, so Klyn does not draw the ring.",
    standbyWhy:
      "File cache and buffers kept to speed things up. The kernel gives it back instantly if needed.",
    compressedWhy: "Memory the kernel compresses (zram or zswap) to avoid using the disk.",
    kernelWhy: "Memory of the kernel itself and drivers.",
    explainUsed:
      'High "in use" memory is normal on Linux: the kernel uses free RAM as a file cache to keep the computer fast and gives it back instantly when a program asks. What matters is commit and swap.',
    explainNoClean:
      'Klyn does not "clean RAM": it does not speed anything up and only forces the kernel to reload data from disk. If memory is truly short, the safe fix is closing heavy programs (see Performance) or adding RAM.',
    processesWhy:
      "The 15 using the most private memory (the part only that process uses). A running program using memory is normal; what matters is whether it keeps growing. Ending a program frees its memory, but unsaved work in it is lost. Essential system processes show as protected.",
    growthRule:
      "Leak hint: private memory rose at least 50 MiB over 10 min or more, steadily (R² ≥ 0.9). It is a hint, not proof: a program may just be loading data. Klyn closes nothing on its own; if you decide to close one, use the Performance screen, which shows what will be affected. Critical system processes are protected and can never be ended.",
  },
  storage: {
    cleanup: {
      planTitle: { recycle: "What will be sent to the Trash" },
      allowed: {
        recycle: "Allowed. It goes to your user's Trash; restore it from the file manager.",
        permanent:
          "Allowed. It will be deleted for good, with no way back (may ask for administrator authorization).",
      },
      confirm: { recycle: "Send to Trash" },
      result: { recycle: "{{ok}} item(s) sent to the Trash; {{bad}} could not be sent." },
      needsPermanent:
        "This category needs administrator rights and deletes for good. Enable permanent deletion in Settings to use it.",
      elevation: "Needs administrator authorization to clean.",
    },
  },
  focus: {
    settings: {
      intro:
        "Instead of closing programs, Focus Mode switches to the performance power profile (when the system has power-profiles-daemon) and, on X11, recognises full-screen programs. When it turns off, everything goes back.",
      never:
        "Focus Mode does not close programs, use a driver or change the priority of processes you could not restore yourself. It only does what can be undone.",
    },
  },
  dashboard: {
    detailsHelp: "Where each number comes from and what the system answered.",
    temperatureWhy:
      "The kernel only exposes temperature when the hardware has a sensor and its driver is loaded. Klyn does not estimate or invent this value.",
  },
  modules: { startup: { description: "Items and services that start with the session." } },
  temperature: {
    fallback: "using the system thermal zone because there is no answer from: {{list}}",
    approximate: "approximate: system thermal zone, not the chip itself",
    why: {
      cpu: "The kernel did not expose a processor temperature sensor. Loading the right module (for example coretemp, k10temp or zenpower) usually fixes it. Klyn does not install any driver for this.",
      gpu: "No graphics card temperature sensor was found. On NVIDIA the proprietary driver is needed; on AMD and Intel the kernel driver (amdgpu, i915) exposes the sensor.",
    },
    sources: { acpi: "system thermal zone" },
  },
  relief: {
    intro:
      "Klyn looks for background programs from a closed, reviewed list that have no window right now. You see the list first, tick what you want and confirm. Nothing is ended on its own.",
    resultFailed_one: "{{count}} was not ended (it had changed or the system refused).",
    resultFailed_other: "{{count}} were not ended (they had changed or the system refused).",
    freedNone:
      "Available memory did not grow in a measurable way: the system already reused the space.",
    mayReopen: "The system or the program itself may reopen some of them, and that is normal.",
    cacheNote:
      "Klyn does not touch the kernel cache memory: it holds recently used files and makes the computer faster.",
  },
  background: {
    body: "Closing with X hides the window, but Klyn stays open in the system tray. Some environments (such as GNOME without an indicator extension) show no tray.",
  },
  settings: {
    backgroundHelp:
      "When on, X only hides the window and Klyn stays in the system tray. To really quit, use “Quit” in the icon menu. When off, X closes the program. In environments without a tray (such as plain GNOME), leave it off.",
    quarantineHelp:
      "When Klyn removes something that does not go to the Trash, the item is kept and can be restored until this period ends. After that it is deleted for good.",
    destinationHelp:
      "Quarantine keeps the items and lets you restore them in Klyn. Trash sends them to your user's Trash. Permanent deletion removes them for good, with no way back, and unlocks cleaning system caches such as /var/cache/apt (asks for administrator authorization).",
    destinations: { recycle: "System Trash" },
  },
};

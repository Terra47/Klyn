<p align="center">
  <a href="https://github.com/Terra47/Klyn/releases/download/launcher-latest/Klyn-Launcher-setup.exe"><img src="docs/images/topo.en.svg" alt="Understand your PC. Download Klyn Launcher." width="100%"></a>
</p>

<p align="center">
  <a href="README.md">Português</a> · English
  ·  <a href="https://github.com/Terra47/Klyn/releases/latest"><img alt="Latest Klyn release" src="https://img.shields.io/github/v/release/Terra47/Klyn?color=444444"></a>
  ·  <a href="LICENSE">PolyForm Noncommercial 1.0.0</a>
</p>

# Klyn

Klyn is a system monitor and maintenance tool for Windows 10 and 11, installed and updated by Klyn Launcher. It shows CPU, memory, GPU and disk in real time, lists what takes up space and what starts with Windows, and runs cleanups only after showing what will change.

It is free, runs locally and needs no account. The source code can be read in this repository.

The app is available in Portuguese and English. This page is the English version of the [Portuguese README](README.md); screenshots show the Portuguese interface.

<p align="center">
  <a href="docs/images/demo.mp4"><img src="docs/images/demo.gif" alt="Klyn Launcher opening Klyn and browsing Dashboard, Performance and Cleanup with preview. Example values." width="100%"></a>
</p>

<p align="center"><sub>Demo with example values. <a href="docs/images/demo.mp4">Watch as video</a>.</sub></p>

[Download](#install) · [Screenshots](#klyn-up-close) · [What it does](#what-it-does) · [How it works](#how-it-works) · [Safety](#safety-and-privacy) · [Roadmap](#roadmap) · [FAQ](#faq) · [License](#license-and-credits)

<p align="center">
  <img src="docs/images/divisor-01.en.svg" alt="" width="100%">
</p>

## Why it exists

Cleaner programs usually promise to "free RAM", hide where their numbers come from and delete files without showing the list. Klyn does the opposite: every value comes from a Windows API and the screen says which one. When a reading does not exist on a PC, the screen shows "unavailable" with the reason, never an estimate.

| Principle | How it works |
|---|---|
| Direct readings | Reads PDH counters, WMI and Windows APIs, the same sources Task Manager uses, and shows the source of each value. |
| Mandatory preview | Deleting, uninstalling or disabling an item first shows the exact list of what changes. |
| Quarantine | Cleanup moves files to a folder you can restore from. Permanent deletion is an option, off by default. |
| Memory | There is no "clean RAM" button. The memory screen lists programs that can be closed, and Klyn ends one only after you confirm. |
| No driver | It never installs or loads a kernel driver. With no sensor available, temperature shows as unavailable. |
| Local | No account, no telemetry, no data sent anywhere. |

<p align="center">
  <img src="docs/images/divisor-02.en.svg" alt="" width="100%">
</p>

## Klyn up close

### Klyn Launcher

Klyn Launcher is the small program that installs, updates and opens Klyn. It runs in user mode: it installs to `%LocalAppData%\Klyn` on Windows (and `~/.local/share/klyn` on Linux), with no administrator rights and no `sudo`.

- Before replacing any file, it checks the package size and SHA-256 against what the official manifest says. If they do not match, nothing is installed.
- Offline, it opens the Klyn that is already installed.
- It shows the notes for each version and the current state: ready, update available, downloading, verifying or extracting.
- In Settings, you choose what happens when Klyn opens, verify the installed files, open the folder and remove the Klyn it manages.

<p align="center">
  <img src="docs/images/captura-launcher.png" alt="Klyn Launcher with Klyn 0.10.3 installed: Start Klyn button, version notes and the installed and available versions." width="100%">
</p>

On Linux, the launcher already has the paths and the `.desktop` entry, but the manifest does not yet publish a Klyn package for Linux, and the launcher has not been tested on a real Linux machine.

The images and the video show the real interface with example values. The numbers vary from one computer to another and are not measurements.

### Dashboard

The logo disc shows CPU, memory, GPU and disk at once, each in its own quarter, filled by usage. When all is normal, the screen says "Tudo em ordem." ("All good."). When an alert rule is hit, it names the rule and its limit.

<p align="center">
  <img src="docs/images/captura-painel.png" alt="Klyn dashboard: the logo disc filled by CPU, memory, GPU and disk usage, with uptime, memory in use and temperatures." width="100%">
</p>

### Performance

CPU, memory and GPU charts, real time (30 seconds) or the last 120 seconds, and the process list with CPU and memory use. Heavy programs are flagged, and you can end a process after a confirmation. Protected system processes cannot be ended by Klyn.

<p align="center">
  <img src="docs/images/captura-desempenho.png" alt="Performance screen: CPU, memory and GPU charts and the process list with an End button." width="100%">
</p>

### Memory

The ring shows memory in use, cached and free. A high "in use" figure is normal on Windows, because it uses free RAM as cache and gives it back when a program asks. What matters is commit (the memory the system has already promised to programs) and paging, and that is what this screen explains. To free memory for real there is a closed list of dispensable programs (for example Xbox, Widgets and Phone Link) that only appear when they have no open window, with a preview and a confirmation.

<p align="center">
  <img src="docs/images/captura-memoria.png" alt="Memory screen: usage ring with memory in use, cached and free, and the commit bar." width="100%">
</p>

### Startup

Everything that starts with Windows, with its origin (registry, folder, Task Scheduler), publisher, signature and what each item uses today. You turn each one on or off. Services are on the same screen, and Klyn saves the previous setting of every service you change so you can restore it.

<p align="center">
  <img src="docs/images/captura-inicializacao.png" alt="Startup screen: programs that start with Windows, with publisher, origin, usage and an on/off switch." width="100%">
</p>

### Apps

Installed programs, traditional and from the Microsoft Store, with size, version and publisher. Uninstalling uses the program's own uninstaller. Afterwards Klyn suggests leftovers to clean (folders and registry entries) and only shows the list, it never deletes on its own. A list of protected items is off limits.

<p align="center">
  <img src="docs/images/captura-aplicativos.png" alt="Apps screen: installed programs with version, publisher, size and an Uninstall button." width="100%">
</p>

### Storage

Four tabs: overview (usage per disk, usage over time and disk health), scan, file search and cleanup. Cleanup shows every folder and item before anything happens, and what you clean goes to quarantine. Rarely used files can be moved to another disk, with a SHA-256 check before the original is removed.

<p align="center">
  <img src="docs/images/captura-armazenamento.png" alt="Storage screen: usage of disks C and D, usage over time with a forecast of when each fills, and disk health." width="100%">
</p>

In the Cleanup tab, each category shows what will be moved before anything happens, and nothing leaves without your confirmation.

<p align="center">
  <img src="docs/images/captura-limpeza.png" alt="Cleanup tab in Storage: cleanup categories and the exact list of what will be moved to quarantine." width="100%">
</p>

### Tools

Diagnostics that only run when you ask: a bottleneck summary (what limits the PC most right now), hardware (processor, graphics card, memory modules and slots, disks, motherboard), battery, critical Windows events with guidance, a repair guide (SFC and DISM) and a system report with no personal data that you can compare with another one.

<p align="center">
  <img src="docs/images/captura-ferramentas.png" alt="Tools screen: bottleneck summary and hardware description (system, processor, graphics card, memory and disks)." width="100%">
</p>

## What it does

| Area | Features |
|---|---|
| Monitoring | Live CPU, memory, GPU and disk; 30 and 120 second charts; processes by CPU and memory, with filters and a per-process menu; uptime; Klyn's own recent activity. |
| Memory | Cache, commit, paging and compression; pressure assessment with the rule and limit in view; free memory from a reviewed list; end a heavy process with confirmation. |
| Storage | Overview per disk; quick, complete, per-disk or per-folder scan; duplicate files by content (SHA-256); file search; cleanup with preview; quarantine with restore and a configurable period; forecast of when a disk fills; move rarely used files to another disk with SHA-256 verification; a corner notice and a Windows notification when a long scan ends; optional automatic cleanup. |
| Disk health | The state of each disk as Windows reports it, with SMART attributes when the disk provides them (the full table needs administrator rights). |
| Startup and services | Startup items with measured impact and signature; on and off; services with the previous setting saved; optional restore point before changing services; filters, a "Requires administrator" badge, undo for changes and services grouped by session; heavy items highlighted and a "Clean boot" with a before and after summary. |
| Apps | One list, sorted by size; badges (Store, driver, Xbox); grouping by family; filter for old and rarely used apps; copy path and open folder; uninstall through the program's uninstaller or the system (Store); leftover suggestions afterwards. |
| Tools | Hardware (including memory modules, slots and speed), battery, critical Windows events with sorting, filters and guidance, a repair guide (SFC and DISM), a system report with no personal data and a summary, a comparer for two reports and a bottleneck summary (what limits the PC most right now). |
| Temperature | CPU and GPU when a source exists (NVIDIA, HWiNFO, Core Temp, LibreHardwareMonitor and others); the Windows thermal zone as an approximation. With no source, unavailable plus a guide to enable one. |
| Preferences | Light or dark theme, Portuguese and English, opening animation, administrator mode, tray background mode, preferences backup and restore. |

## How it works

<p align="center">
  <img src="docs/images/fluxo.en.svg" alt="Five steps: measure, explain, preview, confirm, undo." width="100%">
</p>

1. Measure: reads what Windows reports and shows where each number came from.
2. Explain: each screen says what the value means and when it becomes a problem.
3. Preview: before deleting, uninstalling or disabling, it lists what will change.
4. Confirm: the decision is yours. Klyn asks for administrator rights (UAC) only for the action that needs them.
5. Undo: cleanup goes to quarantine and can be restored within the retention period.

### What it refuses to do

- Clean system folders or your personal documents, or end critical processes and services. A list of protected items exists.
- Delete without a preview.
- Install or load a kernel driver.
- Download anything on its own. To enable sensors it only opens the program's official page in your browser, when you click.

<p align="center">
  <img src="docs/images/divisor-03.en.svg" alt="" width="100%">
</p>

## Install

You need Windows 10 (22H2) or Windows 11.

1. [Download Klyn Launcher](https://github.com/Terra47/Klyn/releases/download/launcher-latest/Klyn-Launcher-setup.exe) (`Klyn-Launcher-setup.exe`).
2. Open the downloaded file. If **"Windows protected your PC"** appears, click **More info** and then **Run anyway**.
3. In the launcher, click install. It downloads Klyn, checks the SHA-256 and installs to `%LocalAppData%\Klyn`, without asking for administrator rights.
4. Click **Iniciar Klyn** (Start Klyn). From then on, the launcher only downloads something when there is a new version.

Klyn asks whether it should always open as administrator. The default answer is no, and you can change it later in Settings. The direct installer for version 0.10.2 is still on the [release page](https://github.com/Terra47/Klyn/releases/tag/v0.10.2).

### About the Windows warning

Klyn is free and does not use a code-signing certificate, which is paid and renewed every year. SmartScreen distrusts any new unsigned program, so it shows the warning. It does not mean the file is dangerous. Download only from this page and check the file if you want to.

### Check the file (optional)

The launcher checks the Klyn package by itself. To check the launcher installer, compare its SHA-256 with `SHA256SUMS.txt` on the release page. In PowerShell, in the download folder:

```powershell
Get-FileHash .\Klyn-Launcher-setup.exe -Algorithm SHA256
```

The result must match the file.

### Uninstall

To remove Klyn and the files the launcher manages, use **Settings** inside Klyn Launcher. To remove the launcher itself, use **Windows Settings → Apps**, like any program. If you turned on automatic cleanup, the uninstaller also removes its task.

<p align="center">
  <img src="docs/images/divisor-04.en.svg" alt="" width="100%">
</p>

## Safety and privacy

- No account and no telemetry. Klyn does not send data from the computer. Klyn Launcher only connects to the project's official manifest and to GitHub Releases, to learn the current version and download the package whose SHA-256 it checks. The other possible connection happens when you click to open a sensor program's official page in your browser.
- Protected items: system folders, personal documents, and critical processes and services cannot be changed by Klyn.
- Minimum permissions: the app starts without administrator rights. A separate helper asks for elevation (UAC) only for what needs it and shows what will change.
- No kernel driver.
- Change log: everything Klyn changes is recorded and shown under "Recent activity". If the log cannot be opened, no change is made.
- Security issues: see [SECURITY.md](.github/SECURITY.md).

<p align="center">
  <img src="docs/images/divisor-05.en.svg" alt="" width="100%">
</p>

## Roadmap

| | Status |
|---|---|
| Windows 10 22H2 and Windows 11 | Available through Klyn Launcher (Klyn 0.10.3). Tested on one real machine running Windows 10; more testing on Windows 11 and other computers is under way. |
| Automatic cleanup with Klyn closed | Available, off by default. Still needs more testing on different computers. |
| Linux | Planned, no date. The launcher already has the user-level paths and the entry, but it has not been tested on a real Linux machine and there is no Klyn package for Linux. Klyn's code only reads CPU, memory and processes on Linux. |
| Code signing | Not planned. The project is free and uses no certificate. |

<p align="center">
  <img src="docs/images/divisor-06.en.svg" alt="" width="100%">
</p>

## FAQ

**Is it safe?** The code can be read and Klyn blocks critical system items, but this is a beta version. If you are about to delete something important, keep quarantine as the destination, which is the default.

**Why does it not clean RAM?** Because it does not help. Windows uses free memory as cache and gives it back when a program asks. Forcing a clean only makes the computer reread data from disk. Klyn offers a list of programs that are safe to close.

**Why did Windows warn me during install?** See [About the Windows warning](#about-the-windows-warning).

**Why is temperature unavailable?** Windows does not hand out CPU temperature without a vendor driver, and Klyn does not use kernel drivers. If you have HWiNFO, Core Temp or LibreHardwareMonitor open, it reads from there. On NVIDIA cards it reads through the card's driver. The screen explains how to enable it.

**Does it work on Windows 11?** It was built for both, but so far it has only been tested on a real machine running Windows 10.

**What about Linux?** Planned, no date. The launcher has planned support, but there is no Klyn package for Linux yet.

**Can I use it at work?** The license does not allow commercial use. See below.

**I found a bug. What now?** Open an [issue](https://github.com/Terra47/Klyn/issues) with the version, what happened and what you expected. For security problems, use [SECURITY.md](.github/SECURITY.md).

<p align="center">
  <img src="docs/images/divisor-07.en.svg" alt="" width="100%">
</p>

## Development

Klyn is written in Rust (core and system integration) and Tauri 2 with React and TypeScript (interface), with SQLite for local history. The launcher lives in `apps/launcher`, and the download, verification and extraction logic in `crates/klyn-distribution`, the only crate that uses the network. The document that guides the project, with decisions, architecture and safety rules, is [KLYN_GUIDE.md](docs/KLYN_GUIDE.md) (in Portuguese).

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 scripts/check_architecture.py
pnpm --filter @klyn/desktop typecheck lint test
pnpm --filter @klyn/launcher typecheck test
```

To contribute, read [CONTRIBUTING.md](.github/CONTRIBUTING.md) and the [CLA](docs/CLA.md) (still a draft, with no legal review).

## License and credits

The code is source-available, under [PolyForm Noncommercial 1.0.0](LICENSE): you can read, use and modify it for non-commercial purposes, but not sell it or remove the credits. It is not open source software in the OSI sense. The name and mark Klyn are protected separately (see [TRADEMARKS.md](docs/TRADEMARKS.md)).

Authored by [Terra47](https://github.com/Terra47).

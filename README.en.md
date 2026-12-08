<p align="center">
  <img src="docs/images/banner.en.svg" alt="Klyn. Look after your PC without guesswork." width="100%">
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: PolyForm Noncommercial 1.0.0" src="https://img.shields.io/badge/license-PolyForm%20Noncommercial-444444"></a>
  <a href="https://github.com/Terra47/Klyn/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Terra47/Klyn?color=444444"></a>
  <img alt="Platform: Windows 10 and 11" src="https://img.shields.io/badge/platform-Windows%2010%20%C2%B7%2011-444444">
  <img alt="Linux: planned" src="https://img.shields.io/badge/Linux-planned-444444">
</p>

<p align="center">
  <a href="README.md">Português</a> · English
</p>

# Klyn

Klyn is a free Windows app that shows what is going on inside your computer and helps you keep it in order. You see CPU, memory, GPU and disk in real time, find out what takes up space, what starts with Windows and what can be cleaned, and nothing changes until you have seen a preview.

It is made for people who want to understand their PC without a pile of separate tools, and without the distrust that "optimizers" promising miracles earn. Everything runs on your computer: no account, no telemetry, and none of your data leaves the machine.

**On this page:** [Why it exists](#why-it-exists) · [Install](#install) · [What it does](#what-it-does) · [How it works](#how-it-works) · [Safety and privacy](#safety-and-privacy) · [FAQ](#faq) · [Development](#development) · [License](#license-and-credits)

The app is in Portuguese and English. This page is a short English version of the [Portuguese README](README.md).

## Screenshots

<p align="center">
  <img src="docs/images/captura-painel.png" alt="Klyn dashboard: the logo disc filled by CPU, memory, GPU and disk usage, with the message Tudo em ordem." width="100%">
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/images/captura-desempenho.png" alt="Performance screen with CPU, memory and GPU charts and the process list."></td>
    <td width="50%"><img src="docs/images/captura-memoria.png" alt="Memory screen with the usage ring, cache, free memory and commit."></td>
  </tr>
</table>

<p align="center"><sub>Screenshots with demonstration data, made for this README. The numbers are not measurements from a real computer. The app interface is shown in Portuguese.</sub></p>

## Why it exists

"Cleaner" programs often promise more than they deliver: they clean memory (which does not help), delete things without warning and hide where each number comes from. Klyn does the opposite. It measures the way Task Manager does, says where each value came from, and when a reading does not exist on your computer it writes "unavailable" and gives the reason instead of making a value up.

## Install

You need Windows 10 (22H2) or Windows 11.

1. Open the [releases page](https://github.com/Terra47/Klyn/releases/latest) and download `Klyn_..._x64-setup.exe`.
2. Run the installer. If you have an older version, uninstall it first.
3. If Windows shows **"Windows protected your PC"**, click **More info** and then **Run anyway**.

### About the Windows warning

Klyn is free and does not use a code-signing certificate, which is paid and yearly. SmartScreen distrusts any new unsigned program, so it shows this warning. It does not mean the file is dangerous. Download only from this page and, if you want to check, compare the installer's SHA-256 with `SHA256SUMS.txt` from the same release. The whole source code is in this repository.

To uninstall, use **Windows Settings → Apps**, like any program.

## What it does

| Screen | What you get |
|---|---|
| **Dashboard** | The logo disc shows CPU, memory, GPU and disk live. It says "All good." or what needs attention. |
| **Performance** | CPU, memory and GPU charts (real time or last 120 s) and the heaviest processes. |
| **Memory** | Cache, committed memory and paging. A reviewed list of apps you can close to free memory, with a preview. |
| **Storage** | Overview, scan (quick, complete, per disk or per folder), duplicate files, search, cleanup with preview, quarantine with restore, disk health (SMART) and a forecast of when a disk fills up. |
| **Startup** | What starts with Windows, with measured impact and signature, plus services with the previous setting saved for restore. |
| **Apps** | Installed programs, uninstalled through the program's own uninstaller, with a suggestion of leftovers to clean. |
| **Tools** | Hardware, battery, critical Windows events, a system repair guide (SFC and DISM) and a report with no personal data. |
| **Settings** | Light or dark theme, language (Portuguese and English), opening animation, administrator mode, background and preferences backup. |

Good to know:

- **Temperature.** Windows does not hand out CPU temperature without a vendor driver, and Klyn never installs or loads kernel drivers. It reads temperature when a sensor program is already open (HWiNFO, Core Temp, LibreHardwareMonitor), on NVIDIA GPUs, or from the Windows thermal zone (approximate). With no source it shows "unavailable" and a guide to enable one.
- **Background.** Closing with **X** leaves Klyn in the tray next to the clock (under "Show hidden icons"). The icon menu opens it or really quits. You can turn this off in Settings.
- **Automatic cleanup.** Optional and off by default. When on, it runs with Klyn closed, only in the categories you allow, never deletes permanently and by default only touches files older than 7 days.

## How it works

<p align="center">
  <img src="docs/images/fluxo.en.svg" alt="Five steps: measure, explain, preview, confirm, undo." width="100%">
</p>

1. **Measure.** It reads what Windows itself reports and says where each number came from.
2. **Explain.** Each screen says what the value means. High "in use" memory, for example, is usually normal.
3. **Preview.** Before deleting, uninstalling or turning something off, Klyn shows what will change.
4. **Confirm.** You decide. Klyn asks for administrator permission (UAC) only when an action really needs it.
5. **Undo.** By default cleanup goes to a quarantine and can be restored. Deleting for good is an option you turn on.

## Safety and privacy

- No account, no telemetry and no network connection to send data. The only time anything opens the internet is when you click to open a sensor program's official page, in your browser.
- A list of protected items (system folders, critical processes and services) is off limits, even if you ask.
- The app starts without administrator rights. A separate helper asks for elevation only for what needs it.
- No kernel driver, ever.
- To report a security issue, see [SECURITY.md](SECURITY.md).

## FAQ

**Is it safe?** The code is open to read and the app protects critical system items. Still, this is an early version, tested mainly on Windows 10. If you are about to delete something important, use quarantine, which is the default.

**Why does it not clean RAM?** Because it does not help. Windows uses free memory as cache and gives it back when a program asks. Forcing a clean only makes the computer reload data from disk. Klyn offers a list of programs that are safe to close instead.

**Does it work on Windows 11?** It was built for both, but so far it has only been tested on a real machine with Windows 10.

**What about Linux?** Planned, but there is no version yet. Today the code only reads CPU, memory and processes on Linux.

**Can I use it at work?** The license does not allow commercial use. See below.

## Development

Klyn is written in Rust (core and system integration) and Tauri 2 with React and TypeScript (interface), with SQLite for local history. The document that guides the project, with decisions, architecture and safety rules, is [KLYN_MASTER_GUIDE.md](KLYN_MASTER_GUIDE.md) (in Portuguese).

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 scripts/check_architecture.py
pnpm --filter @klyn/desktop typecheck lint test
```

To contribute, read [CONTRIBUTING.md](CONTRIBUTING.md) and the [CLA](CLA.md) (still a draft, with no legal review).

## License and credits

The code is **source-available** under [PolyForm Noncommercial 1.0.0](LICENSE): you can read, use and modify it for non-commercial purposes, but you may not sell it or remove the credits. It is not open source software in the OSI sense. The name and mark **Klyn** are protected separately (see [TRADEMARKS.md](TRADEMARKS.md)).

Made by [Terra](https://github.com/Terra47).

<p align="center">
  <img src="images/baixar-topo.en.png" alt="Download Klyn. Launcher, installers and packages for each system." width="100%">
</p>

<p align="center">
  <a href="BAIXAR.md">Português</a> · English
  ·  <a href="../README.en.md">Back to the README</a>
  ·  <a href="https://github.com/Terra47/Klyn/releases">All releases</a>
</p>

Klyn runs on Windows 10 and 11 and on Linux (x86_64). There are two ways in: **Klyn Launcher**, which installs and updates Klyn by itself, and **direct packages**, for those who prefer the distribution's package manager.

No file is digitally signed (the project is free and uses no certificate). Check the SHA-256 of each file, as shown in [Check the file](#check-the-file).

<h2><a name="choose-a-format"></a><img src="images/baixar-divisor-01.en.png" alt="Choose a format" width="100%"></h2>

| System | Recommended | Alternatives |
|---|---|---|
| Windows 10 and 11 | Launcher (`Klyn-Launcher-setup.exe`) | Direct installer from the Release |
| Ubuntu, Linux Mint, Pop!_OS, Zorin, Debian and derivatives | `.deb` | Launcher (AppImage), tar.gz |
| Fedora, RHEL, Rocky, AlmaLinux, openSUSE and derivatives | `.rpm` | Launcher (AppImage), tar.gz |
| Arch Linux, Manjaro, EndeavourOS | tar.gz with `--system` | Launcher (AppImage) |
| Any other distribution with glibc | Launcher (AppImage) | tar.gz |

The Launcher installs Klyn in your user folder, with no administrator rights and no `sudo`, so it **does not include the operations that need administrator rights** (cleaning system caches, changing services, removing packages). To get them, use the `.deb`, the `.rpm` or the tar.gz with `--system`.

<h2><a name="windows"></a><img src="images/baixar-divisor-02.en.png" alt="Windows" width="100%"></h2>

1. Download [`Klyn-Launcher-setup.exe`](https://github.com/Terra47/Klyn/releases/download/launcher-latest/Klyn-Launcher-setup.exe).
2. Run it. Windows may show the SmartScreen warning, because the file is not signed: choose **More info** and then **Run anyway**.
3. In the Launcher, click install. Klyn goes to `%LocalAppData%\Klyn`.

<h2><a name="linux"></a><img src="images/baixar-divisor-03.en.png" alt="Linux" width="100%"></h2>

The links below always point to the latest version. The commands download the file into the current folder.

### Ubuntu, Linux Mint, Debian and derivatives (`.deb`)

```sh
curl -LO https://github.com/Terra47/Klyn/releases/latest/download/Klyn-linux-x86_64.deb
sudo apt install ./Klyn-linux-x86_64.deb
```

`apt` installs the dependencies (WebKitGTK 4.1, GTK 3 and polkit). To remove: `sudo apt remove klyn`.

### Fedora, RHEL, Rocky and AlmaLinux (`.rpm`)

```sh
curl -LO https://github.com/Terra47/Klyn/releases/latest/download/Klyn-linux-x86_64.rpm
sudo dnf install ./Klyn-linux-x86_64.rpm
```

### openSUSE (`.rpm`)

```sh
curl -LO https://github.com/Terra47/Klyn/releases/latest/download/Klyn-linux-x86_64.rpm
sudo zypper --no-gpg-checks install ./Klyn-linux-x86_64.rpm
```

`--no-gpg-checks` is needed because the file is not signed.

### Launcher (AppImage)

Works on any distribution with glibc 2.35 or newer and WebKitGTK 4.1.

```sh
curl -LO https://github.com/Terra47/Klyn/releases/download/launcher-latest/Klyn-Launcher-x86_64.AppImage
chmod +x Klyn-Launcher-x86_64.AppImage
./Klyn-Launcher-x86_64.AppImage
```

Klyn is installed in `~/.local/share/klyn` and gets an entry in the application menu.

### tar.gz (any distribution, including Arch)

```sh
curl -LO https://github.com/Terra47/Klyn/releases/latest/download/Klyn-linux-x86_64.tar.gz
tar -xzf Klyn-linux-x86_64.tar.gz
cd klyn-*-linux-x86_64
./install.sh                 # your user only, no administrator rights
sudo ./install.sh --system   # for everyone, in /usr/local, with the administrator operations
```

On Arch, install the dependencies first: `sudo pacman -S webkit2gtk-4.1 gtk3 polkit`. To remove, run `./uninstall.sh` (or `sudo ./uninstall.sh --system`) in the same folder.

### Klyn AppImage, AUR and Flatpak

Klyn's own AppImage (`Klyn-linux-x86_64.AppImage`) is in the Release, but it only does the readings: it has no administrator operations. The AUR package (`klyn-bin`) and the Flatpak have ready-made files in this repository, in [`packaging/`](../packaging), and **have not been published yet** to the AUR or Flathub. The Flatpak runs in an isolated sandbox, sees only the processes inside that sandbox and does no administrator operations.

<h2><a name="what-each-format-does"></a><img src="images/baixar-divisor-04.en.png" alt="What each format does" width="100%"></h2>

| Feature | `.deb`, `.rpm` and tar.gz `--system` | Launcher, AppImage and user tar.gz |
|---|---|---|
| Dashboard, Performance, Memory, Storage, Tools | Yes | Yes |
| Cleaning the user's files, with a preview | Yes | Yes |
| Cleaning system caches (apt, dnf, journal) | Yes, with the administrator password | No |
| Changing services and removing packages | Yes, with the administrator password | No |
| Updates | Through the package manager (download the new version) | Through the Launcher |

<h2><a name="requirements-and-testing"></a><img src="images/baixar-divisor-05.en.png" alt="Requirements and testing" width="100%"></h2>

- x86_64 (64-bit). There is no ARM or 32-bit version.
- Linux with glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 41 or equivalents and later).
- WebKitGTK 4.1 and GTK 3. The `.deb` and `.rpm` packages bring the dependencies by themselves.
- X11 or Wayland. Full-screen program detection (Focus Mode) only works on X11.
- Alpine (musl) and NixOS are not covered for now.

**What was tested.** On every change, the `.deb` and the `.rpm` are installed in containers of Ubuntu 22.04 and 24.04, Debian 12 and 13, Fedora 41 and 42 and openSUSE Tumbleweed, and the tar.gz on Arch Linux. Klyn is also opened on a virtual screen. This proves the dependencies resolve and the program starts. It does not replace testing on a real machine of each distribution: reports are welcome in the [issues](https://github.com/Terra47/Klyn/issues).

<h2><a name="check-the-file"></a><img src="images/baixar-divisor-06.en.png" alt="Check the file" width="100%"></h2>

On Linux, also download `SHA256SUMS-linux.txt` from the same Release and run, in the folder with the files:

```sh
sha256sum -c --ignore-missing SHA256SUMS-linux.txt
```

On Windows, compare the PowerShell result with `SHA256SUMS.txt`:

```powershell
Get-FileHash Klyn-Launcher-setup.exe -Algorithm SHA256
```

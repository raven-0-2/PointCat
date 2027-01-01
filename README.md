<h1 align="center">PointCat</h1>

<p align="center">
  <strong>A tiny cat that chases your mouse and steps aside when you type.</strong><br>
  v2.0.0 &nbsp; · &nbsp; Tauri 2 &nbsp; · &nbsp; Rust &nbsp; · &nbsp; HTML Canvas
</p>

<p align="center">
  <a href="#downloads"><strong>Downloads</strong></a> &nbsp; · &nbsp;
  <a href="#installation">Installation</a> &nbsp; · &nbsp;
  <a href="#customization">Customization</a> &nbsp; · &nbsp;
  <a href="USER_GUIDE.md">User guide</a> &nbsp; · &nbsp;
  <a href="#build-from-source">Build from source</a>
</p>

<p align="center">
  <img src="docs/images/pointcat.gif" width="560" alt="A black cat with yellow eyes turns, walks and runs after the pointer ball">
</p>

Move slowly and the cat pads along behind you. Flick the mouse and it breaks into a run. Click a text field and the cat walks to a corner. When you finish typing and click outside, it runs back to the ball.

**Click at the centre of the ball.** The cat lets clicks pass through to the app underneath. On macOS and Wayland, use the visible system pointer.

> **Pause or resume** with <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>C</kbd> on Windows and Linux, or <kbd>Control</kbd> + <kbd>Option</kbd> + <kbd>C</kbd> on macOS. You can also switch **Enable PointCat** on the Dashboard.

## Downloads

**PointCat 2.0.0** · [Release notes and checksums](https://github.com/raven-0-2/PointCat/releases/tag/2.0.0)

<p align="center">
  <a href="https://github.com/raven-0-2/PointCat/releases/download/2.0.0/PointCat-2.0.0-x64.msi"><img src="docs/downloads/2.0.0-windows-msi.svg" width="256" alt="Download PointCat 2.0.0 Windows installer (MSI · x64, 6.3 MiB)"></a>
  <a href="https://github.com/raven-0-2/PointCat/releases/download/2.0.0/PointCat-2.0.0-x64-portable.zip"><img src="docs/downloads/2.0.0-windows-zip.svg" width="256" alt="Download PointCat 2.0.0 Windows portable (ZIP · x64, 6.5 MiB)"></a><br>
  <a href="https://github.com/raven-0-2/PointCat/releases/download/2.0.0/PointCat-2.0.0-linux-amd64.deb"><img src="docs/downloads/2.0.0-linux-deb.svg" width="256" alt="Download PointCat 2.0.0 Ubuntu 24.04 (DEB · x86-64, 2.9 MiB)"></a>
  <a href="https://github.com/raven-0-2/PointCat/releases/download/2.0.0/PointCat-2.0.0-linux-x86_64.AppImage"><img src="docs/downloads/2.0.0-linux-appimage.svg" width="256" alt="Download PointCat 2.0.0 Linux AppImage (AppImage · x86-64, 4.5 MiB)"></a><br>
  <a href="https://github.com/raven-0-2/PointCat/releases/download/2.0.0/PointCat-2.0.0-macOS-source.zip"><img src="docs/downloads/2.0.0-macos-source.svg" width="256" alt="Download PointCat 2.0.0 macOS source kit (ZIP · Intel + Apple Silicon, 815 KiB)"></a>
</p>

**Wayland add-ons for 2.0.0** · Install the Linux app first, then choose the integration for your desktop. Both are [experimental](#wayland).

<p align="center">
  <a href="https://github.com/raven-0-2/PointCat/releases/download/2.0.0/PointCat-2.0.0-gnome.zip"><img src="docs/downloads/2.0.0-gnome.svg" width="256" alt="Download PointCat 2.0.0 GNOME extension (Wayland · ZIP, 2.3 KiB)"></a>
  <a href="https://github.com/raven-0-2/PointCat/releases/download/2.0.0/PointCat-2.0.0-kwin.kwinscript"><img src="docs/downloads/2.0.0-plasma.svg" width="256" alt="Download PointCat 2.0.0 Plasma 6 script (Wayland · KWin, 1.3 KiB)"></a>
</p>

**PointCat 1.0.0** · [Previous Windows release](https://github.com/raven-0-2/PointCat/releases/tag/v1.0.0)

<p align="center">
  <a href="https://github.com/raven-0-2/PointCat/releases/download/v1.0.0/PointCat-1.0.0-x64.msi"><img src="docs/downloads/1.0.0-windows-msi.svg" width="256" alt="Download PointCat 1.0.0 Windows installer (MSI · x64, 5.6 MiB)"></a>
  <a href="https://github.com/raven-0-2/PointCat/releases/download/v1.0.0/PointCat-1.0.0-x64-portable.zip"><img src="docs/downloads/1.0.0-windows-zip.svg" width="256" alt="Download PointCat 1.0.0 Windows portable (ZIP · x64, 5.8 MiB)"></a>
</p>

## Installation

Quit any running copy before upgrading. Choose your platform for setup instructions.

[Windows](#windows) · [Linux](#linux) · [Wayland](#wayland) · [macOS](#macos)

### Windows

On Windows 10 or 11 x64, install the **MSI** and open **PointCat** from Start. For the **portable ZIP**, extract the whole archive and run `pointcat.exe`. Keep `WebView2Loader.dll` next to it.

PointCat needs the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). The Windows app and installer are unsigned, so Windows may show an unknown-publisher prompt.

Double-click the cat in the notification area to open Settings. Closing Settings leaves the cat running. Right-click the tray icon and select **Quit PointCat** to exit.

### Linux

PointCat was tested on Ubuntu 24.04 with a composited virtual X11 desktop. For the DEB package, open a terminal in the download folder.

```sh
sudo apt install ./PointCat-2.0.0-linux-amd64.deb
pointcat --settings
```

<details>
<summary><strong>Run the AppImage instead</strong></summary>

The AppImage uses your system's GTK 3, WebKitGTK 4.1, AT-SPI 2, Ayatana AppIndicator, X11 libraries and PulseAudio utilities.

```sh
chmod +x PointCat-2.0.0-linux-x86_64.AppImage
./PointCat-2.0.0-linux-x86_64.AppImage --settings
```

If FUSE is unavailable, insert `--appimage-extract-and-run` before `--settings`. Run the command again to reopen Settings if your desktop hides tray icons.

</details>

### Wayland

Wayland requires XWayland. Use the [Wayland setup guide](USER_GUIDE.md#wayland) for the DEB package. For the AppImage, install the matching [add-on](#downloads).

- **GNOME** — Install `PointCat-2.0.0-gnome.zip` with GNOME Extensions. The extension forwards movement, button state and scroll events available to the shell.
- **KDE Plasma 6** — Import `PointCat-2.0.0-kwin.kwinscript` under **Window Management → KWin Scripts**. It forwards movement only. Click, drag and scroll reactions are unavailable.

The integration supplies the pause shortcut and keeps the system pointer visible. The event handling was tested on a simulated desktop. Live GNOME and Plasma testing is pending.

### macOS

The source kit targets macOS 12 or later. Intel and Apple Silicon passed Rust checks. Native builds and desktop testing are still pending.

On a Mac with [Rust](https://rustup.rs/) and Xcode Command Line Tools installed, extract the source kit and run these commands from its folder.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
bash build-macos.command
```

The script builds a universal app and creates a locally signed DMG in `dist/`. Use `bash build-macos.command --native` for only the current Mac. See the [macOS guide](USER_GUIDE.md#macos) for permissions and installation.

## Things to try

![PointCat swatting the ball, pulling yarn, rolling into a somersault and meowing](docs/images/reactions.png)

| Try this | What the cat does |
| --- | --- |
| Click left, right or middle | Swats with the left paw, right paw or both. |
| Hold the left button and drag | Pulls a second ball on a string. |
| Scroll down or up | Tucks into a forward or backward roll. Keep scrolling to stay curled up. |
| Shake the mouse | Wobbles with a gentle shake or spins and tumbles with a fast one. |
| Leave the mouse still | Sits after 3 seconds, lies down after 10 and falls asleep after 30. Move to wake it. |
| Change the volume | Shows a **MEOW!** bubble and plays an optional meow. |

On Windows, the cat also chases its tail when the pointer changes to a busy cursor. You can turn on **Mew on notifications** or [OBS recording mode](USER_GUIDE.md#typing-and-recording-on-windows).

## Customization

Open **Settings → Appearance** and try an orange coat with dark stripes. The preview shows your changes as you make them. Its play and pause buttons control the preview independently of the desktop cat.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="screenshots/dark.png">
  <img src="screenshots/light.png" alt="PointCat Appearance settings with a live cat preview, coat and eye colours, tabby stripes and outline controls" width="920">
</picture>

| Settings page | What you can change |
| --- | --- |
| **Appearance** | Coat, eyes, tabby stripe colour, size, outline colour and thickness. |
| **Pointer & balls** | Give the pointer and drag toy different colours, sizes and designs. Choose Solid, Bullseye, Star, Stripes or Yarn. |
| **Movement** | Walking and running speeds, following distance, smoothness and turning. |
| **Position & typing** | Pick a resting corner. Set separate speeds for leaving and returning, and choose a walk or run for each trip. |
| **Animations** | Preview 17 reactions, switch them on or off, and adjust idle timers and shake sensitivity. |
| **Sound** | Test the meow, adjust its volume and choose when the bubble appears. |
| **General** | Choose a theme, start at login, reduce motion or export and import settings as JSON. |

<details>
<summary><strong>More screenshots</strong> · Pointer and drag balls, Linux desktop, About</summary>

![Independent pointer ball and drag toy settings](screenshots/balls.png)

![PointCat following the pointer outside Settings on an Ubuntu X11 test desktop](screenshots/linux.png)

![General preferences and About PointCat](screenshots/about.png)

</details>

## Privacy and cursor recovery

PointCat runs offline. It has no telemetry, update client or online account. The artwork and synthesized meow are bundled with the app. Typing detection checks whether a field is editable. PointCat does not record keystrokes, read typed text or save pointer history.

On Windows and supported X11 sessions, a separate watchdog helps restore the system pointer if PointCat stops responding. Windows also restores it on lock, sleep or display power-off. macOS and Wayland keep the system pointer visible.

**If the Windows pointer is missing**, press **Ctrl + Alt + C**. If necessary, quit PointCat and run the following command from the folder containing the executable.

```powershell
.\pointcat.exe --restore-cursor
```

See [cursor recovery](USER_GUIDE.md#windows-safety-and-privacy) and [diagnostic logs](USER_GUIDE.md#windows-session-diagnostics) for details.

## Build from source

PointCat uses **Tauri 2** and **Rust** for the desktop app. The cat is drawn in code with vector shapes and animated on an **HTML canvas**. The frontend runs directly from `ui/` without a JavaScript bundler.

| Platform | Build and test instructions |
| --- | --- |
| Windows | [Rust GNU toolchain, WebView2, tests and MSI packaging](USER_GUIDE.md#windows-build-and-tests) |
| Linux | [Ubuntu dependencies, virtual desktop tests, DEB and AppImage packaging](USER_GUIDE.md#linux-build-and-tests) |
| macOS | [Intel, Apple Silicon and universal builds](USER_GUIDE.md#macos) |

With Node.js installed, run `node tools/test-motion.cjs` from the repository root to test the animation logic.

## Report a problem

[Open a GitHub issue](https://github.com/raven-0-2/PointCat/issues) with your PointCat version, operating system, what you did and what happened. On Linux, include your desktop and whether you use X11 or Wayland. For pointer alignment problems, include the number of displays and their scale settings.

---

<p align="center">
  Developed by <strong>R4V3N</strong><br>
  <a href="https://github.com/raven-0-2">GitHub</a> &nbsp; · &nbsp;
  <a href="https://www.linkedin.com/in/redowan-i-sarker/">LinkedIn</a> &nbsp; · &nbsp;
  <a href="https://www.facebook.com/redowan.i.sarker/">Facebook</a>
</p>

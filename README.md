![PointCat v1.0.0 for Windows 10 and 11 — a tiny cat that chases your cursor](docs/images/banner.png)

<p align="center">
  <strong>Developed by R4V3N</strong><br>
  Windows 10 &amp; 11 x64 &nbsp; · &nbsp; Runs offline &nbsp; · &nbsp; No telemetry
</p>

<p align="center">
  <a href="https://github.com/raven-0-2/PointCat/releases/download/v1.0.0/PointCat-1.0.0-x64.msi"><img src="docs/images/installer.svg" width="252" alt="Download PointCat v1.0.0 Windows installer (MSI, 5.6 MiB)"></a>
  &nbsp;
  <a href="https://github.com/raven-0-2/PointCat/releases/download/v1.0.0/PointCat-1.0.0-x64-portable.zip"><img src="docs/images/portable.svg" width="252" alt="Download PointCat v1.0.0 portable edition (ZIP, 5.8 MiB)"></a>
</p>

<p align="center">
  <a href="https://github.com/raven-0-2/PointCat/releases/tag/v1.0.0">Release v1.0.0</a> &nbsp; · &nbsp;
  <a href="#get-started">Get started</a> &nbsp; · &nbsp;
  <a href="#customize-pointcat">Customize</a> &nbsp; · &nbsp;
  <a href="#build-from-source">Build from source</a>
</p>

Move your mouse slowly and a little cat pads after the ball. Flick across the screen and it breaks into a run. Stop for half a minute and you’ll find it asleep.

**The centre of the ball is where you click.** The transparent overlay lets clicks pass through to your apps and leaves keyboard focus where it belongs.

<p align="center">
  <img src="docs/images/pointcat.gif" width="560" alt="A black cat with yellow eyes follows the pointer ball, turns around and breaks into a run">
</p>

> Press <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>C</kbd> to pause PointCat and restore the Windows cursor. Press the same keys again to resume.

## Get started

You’ll need **Windows 10 or 11 x64** and the **Microsoft Edge WebView2 Runtime**. If the runtime is missing, install the x64 Evergreen Standalone Installer from [Microsoft](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) first.

| Choose one | How to run it |
| --- | --- |
| [Windows installer](https://github.com/raven-0-2/PointCat/releases/download/v1.0.0/PointCat-1.0.0-x64.msi) | Open the MSI, then launch **PointCat** from Start. It installs for your Windows account. |
| [Portable ZIP](https://github.com/raven-0-2/PointCat/releases/download/v1.0.0/PointCat-1.0.0-x64-portable.zip) | Extract the entire ZIP and run `pointcat.exe`. Keep `WebView2Loader.dll` beside it. |

Quit any running copy first. If you installed an earlier test build using an MSI, uninstall it from **Settings → Apps** before installing v1.0.0. The executable and installer are unsigned, so Windows may show an unknown-publisher prompt.

Once PointCat starts, **right-click the cat icon in the Windows notification area** to open settings. If the icon is hidden, open the **^** menu by the clock. Choose **Quit PointCat** to exit.

## Things to try

![Four screenshots from the PointCat canvas showing a paw swat, a yarn drag, a tucked somersault and the MEOW! bubble](docs/images/reactions.png)

| Try this | Watch the cat |
| --- | --- |
| Move, turn or speed up | It faces the direction of travel, plants its paws as it walks and bounds after a fast-moving ball. |
| Click left, right or middle | It swats with the left paw, right paw or both paws. |
| Hold the left button and drag | A second ball rolls along on a cord behind the cat. |
| Scroll down or up | It tucks into a forward or backward somersault. Keep scrolling to control the speed. Stop and it finishes the turn on its paws. |
| Shake gently | It wobbles, turns and shows a little heart. |
| Shake hard | It spins, tumbles and gets back up. |
| Change the Windows volume or mute setting | A **MEOW!** bubble appears. The synthesized meow respects the Sound switch, output level and mute state. |
| Hover over a Windows loading cursor | It chases its tail while Windows shows the wait or working pointer. |

### Leave the mouse still

![Four screenshots of an orange tabby sitting, stretching, lying down and sleeping beside a star-patterned ball](docs/images/idle.png)

The cat sits after **3 seconds**, stretches around **6 seconds**, lies down after **10 seconds** and sleeps after **30 seconds**. Nudge the mouse for a sleepy stretch or move farther to get straight back to walking.

### Click into a text box

With **Move aside in text boxes** enabled, the cat walks to the lower-right corner of the active window’s monitor, clear of the taskbar. Your ball stays at the mouse so you can place the caret and select text. Click outside or close the field and the cat runs back, chasing the ball even if you move it.

This setting starts on. Some custom editors don’t expose their editing state or field boundaries to Windows. In those apps, the cat may stay beside the pointer or wait for focus to change before returning.

## Customize PointCat

Open the tray menu to change any of these settings. PointCat remembers your choices between sessions.

| Menu | Options |
| --- | --- |
| **Size** | Small (75%), Normal (100%) or Large (140%) |
| **Colour** | Black, Orange or a custom colour. Enable **Stripes** for a tabby coat with markings that adapt to the base colour. |
| **White outline** | Toggle the cat’s border. The pointer ball keeps its contrasting rim. |
| **Pointer ball** | Choose the colour and pattern of the click target. The default is solid black. |
| **Drag ball** | Style the trailing toy separately. The default is coral yarn. Changes briefly preview the toy. |
| **Sound** | Switch meows on or off. Choose **Test meow** to hear a sample. |
| **Move aside in text boxes** | Let the cat walk to the corner when you type. |
| **Recording mode (OBS)** | Supply a ball image to recorders that capture the Windows cursor separately. |
| **Start with Windows** | Launch at sign-in. Off by default. |

Both balls offer **Solid**, **Bullseye**, **Star**, **Stripes** and **Yarn** designs. Pick Black, Gold, Coral, Sky blue, Mint, Pink or a custom colour.

## Windows panels and screen recording

- **Multiple monitors.** PointCat follows the pointer across screens and adapts to different display scales. The screen edge can crop the cat while the click point stays aligned.
- **Start, notifications and Quick Settings.** On panels that cover the desktop overlay, a compact animated cat follows the ball using a temporary Windows cursor shape. This works with standard arrow, hand, text and crosshair cursors.
- **OBS.** Try Display Capture with cursor capture enabled. If an extra arrow appears, enable **Recording mode (OBS)** in PointCat. If the arrow persists, disable **Capture Cursor** in the OBS source properties. This can also remove the compact cat from recordings of Windows panels.
- **Screen snips and games.** Capture tools can freeze the desktop or omit the pointer. Private app cursors, exclusive full-screen games and secure desktops can also affect visibility.

## Privacy and cursor recovery

PointCat runs locally with no account, analytics, network service or telemetry. The artwork and synthesized meow are bundled with the app. PointCat uses mouse-only Windows Raw Input and registers one emergency shortcut. It doesn’t record keystrokes, read text field contents, save pointer history or capture your screen or microphone.

A separate watchdog must be running before PointCat hides the system cursor. It restores the cursor on pause, exit, lock, display-off, suspend or a missed 1.2-second heartbeat. The timer resets on wake. If the watchdog exits, PointCat restores the cursor before attempting up to three restarts per minute.

<details>
<summary><strong>Restore the cursor manually</strong></summary>

Try **Ctrl + Alt + C** first. If the pointer is still missing, close all PointCat copies. For an installed copy, press **Win + R**, enter the following command and press Enter.

```text
"%LOCALAPPDATA%\Programs\PointCat\pointcat.exe" --restore-cursor
```

For a portable copy, open PowerShell in the extracted folder and run `./pointcat.exe --restore-cursor`.

The temporary cursor shapes can affect other apps using the same Windows cursor role. PointCat keeps a copy of the original shape and leaves saved cursor files unchanged. Emergency recovery reloads the saved Windows scheme, which may reset another cursor utility’s temporary changes. Automatic recovery can fail if both processes are forcibly terminated at once.

</details>

<details>
<summary><strong>Settings, diagnostic logs and uninstalling</strong></summary>

- Preferences live in `%APPDATA%\local.pointcat.desktop\settings.json`. Close PointCat and rename that file to reset your preferences.
- Local logs live in `%LOCALAPPDATA%\PointCat\logs\app.log` and `watchdog.log`. Compare their UTC timestamps for lock, unlock, power events, exit codes and recovery attempts. Logs rotate on launch above 1 MiB.
- Before removing or moving PointCat, turn off **Start with Windows** if enabled and quit the app. Uninstall the MSI through **Settings → Apps**, or delete the extracted portable folder.

</details>

## Build from source

PointCat uses **Tauri v2**, **Rust**, **Windows APIs** and **HTML Canvas**. JavaScript draws the cat from vector shapes and animated joints.

On Windows x64, install the Windows SDK, WebView2, PowerShell and Rustup. The commands below use Scoop for the MinGW compiler. You can also use a compatible 64-bit GCC already on your PATH. Node.js is only needed for the animation tests.

<details>
<summary><strong>Set up, test and package</strong></summary>

Run these commands from the repository root. The initial dependency download requires an internet connection.

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup override set stable-x86_64-pc-windows-gnu
scoop install mingw-winlibs
cargo fetch --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu
```

Once dependencies are cached, close any running copy of the build you intend to replace.

```powershell
.\build.ps1 -Test
node tools/test-motion.cjs
.\build.ps1 -Release
.\package.ps1 -SkipBuild
```

The executable and WebView2 loader appear in `src-tauri\target\release`. The packaging script uses the Windows Installer COM API and MakeCab to create an MSI and portable ZIP in `dist`. Run `.\build.ps1` without switches for a debug build.

</details>

---

<p align="center"><strong>Developed by R4V3N</strong> &nbsp; · &nbsp; <a href="https://github.com/raven-0-2/PointCat/issues">Report a bug or suggest a feature</a></p>

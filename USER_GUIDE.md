# PointCat user guide

**PointCat 2.0.0** · Settings UI 1.1.0 · Developed by **R4V3N**

[Windows](#windows-installation-and-controls) · [Linux](#linux) · [Wayland](#wayland) · [macOS](#macos) · [Settings](#open-settings) · [Cursor recovery](#windows-safety-and-privacy) · [Diagnostics](#windows-session-diagnostics)

PointCat draws an original animated cat that follows your mouse. It runs locally and uses the same Rust preferences, vector art and canvas animation engine across desktop platforms. Settings save automatically. Import or export your colours, ball designs, animation switches and movement preferences in **General**.

| Platform | What to use | Cursor behaviour |
| --- | --- | --- |
| Windows 10/11 x64 | Setup EXE, MSI or portable ZIP | The centre of the ball is the click point. A watchdog protects the cursor. |
| Ubuntu 24.04 x86-64, X11 | Debian package or AppImage | A composited X11 session supports a click-through overlay, XInput2 reactions and XFixes cursor replacement with an independent helper. |
| GNOME or KDE Plasma 6, Wayland | Linux build, XWayland and the matching optional integration | The cat follows a visible system pointer. Position updates come from the desktop shell. |
| macOS 12+ on Apple silicon or Intel | Universal DMG | The cat follows the visible Mac pointer. |

## Linux

![PointCat 2.0 settings and real overlay in an Ubuntu X11 test session](screenshots/linux.png)

On Ubuntu 24.04, install the package from the download directory.

```sh
sudo apt install ./PointCat-2.0.0-linux-amd64.deb
pointcat --settings
```

For the portable build, use a compatible x86-64 distribution with GTK 3, WebKitGTK 4.1, AT-SPI 2, Ayatana AppIndicator, X11 libraries and PulseAudio utilities. This AppImage uses system desktop libraries. Keep the AppImage at a stable location if launching at login.

```sh
chmod +x PointCat-2.0.0-linux-x86_64.AppImage
./PointCat-2.0.0-linux-x86_64.AppImage --settings
```

If FUSE is unavailable, add `--appimage-extract-and-run` before `--settings`. If the desktop hides tray icons, run the same command again to reopen Settings. **General → Quit PointCat** exits the app. Configuration lives in `~/.config/local.pointcat.desktop/settings.json` unless XDG paths override it.

**X11** requires a compositor. Try moving the mouse over Settings and to either screen edge, then use **Ctrl+Alt+C** to pause and resume. The native cursor stays visible when PointCat cannot register the shortcut or establish its XFixes helper. Launch with `POINTCAT_KEEP_CURSOR=1 pointcat` to keep the native pointer on purpose. The helper restores the pointer when its pipe closes or a 1.2-second lease expires. Repeated failures stop cursor replacement.

### Wayland

Wayland requires XWayland and a separate, opt-in desktop integration. Tracking starts when the integration sends pointer updates. If you installed the DEB, run only the command for your desktop as your normal user.

**GNOME**

```sh
sh /usr/share/pointcat/install-integration.sh gnome
```

**KDE Plasma 6**

```sh
sh /usr/share/pointcat/install-integration.sh kde
```

- On GNOME, sign out and back in, then enable PointCat in Extensions. For a portable install use `gnome-extensions install --force PointCat-2.0.0-gnome.zip` and enable the extension after login. GNOME can forward pointer motion, button state and scroll events exposed by the shell.
- On Plasma 6, enable PointCat under **Window Management → KWin Scripts**. For a portable install import `PointCat-2.0.0-kwin.kwinscript` there. The KWin script supplies motion only. It cannot trigger global paw swats, drag or scroll.
- Disable the matching extension or script to stop forwarding. The overlay disappears when updates stop. The session bus carries local pointer coordinates, button bits and wheel deltas while active. No keystrokes, app names, text or pointer history are collected. These integrations are experimental. Their message handling was tested with a simulated session bus and virtual X display. Live GNOME and KDE testing is pending.

## macOS

1. Download [PointCat for Mac](https://github.com/raven-0-2/PointCat/releases/download/2.0.0/PointCat-2.0.0-macOS.dmg) and open the DMG.
2. Drag **PointCat** to the **Applications** shortcut. Eject the disk image and open PointCat from Applications.
3. Open Settings from the cat in the menu bar. Press **Control+Option+C** to pause or resume.

The app is signed locally and has no Apple notarization. If macOS reports an unidentified developer, review [Apple’s guidance on opening downloaded apps](https://support.apple.com/en-us/102445). Only proceed if you trust the source. You can compare the DMG checksum with the one in [the release notes](https://github.com/raven-0-2/PointCat/releases/tag/2.0.0).

For automatic move-aside, grant PointCat Accessibility permission in System Settings if desired. It checks the focused role only. Keep the native pointer as your click target.

### Building on macOS

Only developers rebuilding the app need these tools. The **Build macOS DMG** workflow in GitHub Actions also builds and checks the universal disk image on a hosted Mac.

The source ZIP includes `build-macos.command`. Use macOS 12 or later with Xcode Command Line Tools and Rust installed via rustup. If the tools are missing, run `xcode-select --install` and install [Rust](https://rustup.rs/). From Terminal in the extracted folder, run the following commands.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
bash build-macos.command
```

The script builds both architectures, combines them with lipo, signs the application locally and creates `dist/PointCat-2.0.0-macOS.dmg`. Use `bash build-macos.command --native` for just the current architecture. The first build needs the Rust toolchain and dependency downloads. Set `CARGO_NET_OFFLINE=true` to build from a prepared cache. The application has no online service. The locally signed build is not notarized.

## Differences across desktops

The new ports support a manual **Move aside / come back** command as well as focus detection in accessible editors. Linux uses AT-SPI and macOS uses Accessibility. Audio reactions depend on the default output device. Linux uses `pactl` and `paplay`, and macOS uses Core Audio and `afplay`. Windows notification detection, OBS cursor substitution, busy-cursor detection and the compact Windows shell overlay are Windows-specific. The animation gallery can still demonstrate all poses.

## Windows installation and controls

Double-click the cat in the notification area to open Settings, or right-click it for quick controls and Quit. Check the hidden-icons menu if necessary. **Ctrl+Alt+C** pauses and resumes tracking.

Windows 10 or 11 x64 and the Microsoft Edge WebView2 Runtime are required. The installer works offline. If the runtime is missing, install Microsoft's x64 WebView2 Evergreen Standalone Installer from offline media first.

Quit any running copy and choose one option.

- **Setup EXE** — Double-click [PointCat-2.0.0-x64-setup.exe](https://github.com/raven-0-2/PointCat/releases/download/2.0.0/PointCat-2.0.0-x64-setup.exe), confirm installation and launch **PointCat** from Start.
- **MSI** — Open `PointCat-2.0.0-x64.msi`. This is the same installer included in the EXE. Both install to `%LOCALAPPDATA%\Programs\PointCat` for the current Windows account.
- **Portable ZIP** — Extract the entire ZIP into a folder and open `pointcat.exe`. Keep `WebView2Loader.dll` beside it. Opening PointCat again brings Settings to the front of the existing instance.

The app and both installers are unsigned. Windows may display an unknown-publisher prompt. Start with Windows is off by default. If enabled, it points to the current executable through the current user's Run key. Turn it off before moving or removing that copy. Quit PointCat, then uninstall through Windows Settings > Apps or remove the extracted portable folder.

## Open Settings

Double-click the tray icon, select **Open Settings** from its menu or launch `pointcat.exe --settings`. PointCat opens Settings on first use. Turning on **Launch minimized** starts subsequent sessions in the tray. Closing Settings releases its WebView and leaves the desktop cat active. Use **Quit PointCat** in the tray to exit.

The cat follows the ball over Settings and outside it. The larger playground cat is a separate preview. Its play, pause and pose buttons affect the preview only. Use **Enable PointCat** on the Dashboard or **Ctrl+Alt+C** to pause the desktop cat and restore the Windows cursor.

If Windows returns focus to an old text field as you leave Settings, the cat keeps following the ball. Click in that field or focus another one to make the cat move aside again.

![Light theme with the sunset landscape and coat editor](screenshots/light.png)

- **Appearance** changes the coat, eyes, stripe colour, outline thickness, outline colour and cat size. Type a HEX value or use the picker.
- **Pointer & balls** gives the pointer and drag toy separate colours, designs, sizes and switches. Turning off the pointer decoration leaves a small aiming dot.
- **Movement** adjusts walking, running, follow distance, smoothing, turning and animation speed. Move across the landscape to try the changes.
- **Position & typing** lets you choose a corner and margin, then set walking or running and speed separately for each direction.
- **Animations** includes 17 independent switches and preview buttons, idle timers and shake sensitivity.
- **Sound** controls meow volume, volume-change reactions, the speech bubble and optional **Mew on notifications**. Banner detection uses Windows events and window geometry. Some third-party notifications may be missed or other similar popups may trigger a mew. PointCat never reads the message.
- **General** includes startup, launch behaviour, OBS mode, light, dark and system themes, motion and performance options, reset, and JSON import and export. **About PointCat** lists both versions, the developer, links, privacy details and keyboard shortcuts.

![Dark theme with an orange tabby in the moonlit preview](screenshots/dark.png)

Preferences save locally and the tray reflects changes. Older settings keep their values and new controls start with defaults. Export JSON before resetting or importing a different configuration. Windows startup and the current pause state are separate from the exported preferences.

## Windows tray shortcuts

Right-click the tray icon and select **Colour > Stripes** for a tabby coat. Try **Orange** for a ginger tabby, or use Black or Custom. The default markings adapt to the coat. Choose a stripe colour in Appearance to override it. Stripes start off and are independent of White outline.

Right-click PointCat in the notification area and choose **Pointer ball** to change the target the cat follows, or **Drag ball** to change the larger toy it pulls while you drag. Each has its own settings.

- **Colour** offers Black, Gold, Coral, Sky blue, Mint, Pink and a Custom picker.
- **Design** offers Solid, Bullseye, Star, Stripes and Yarn.

The defaults are a black solid pointer and a coral yarn toy. Changing the toy briefly previews it without a drag. The ball's contrasting rim keeps the click point visible when the cat's white outline is disabled. All combinations keep the same click coordinates.

![Independent ball design and size controls](screenshots/balls.png)

## Try the behaviours on Windows

| Action | What to look for |
| --- | --- |
| Move slowly, speed up, reverse direction | At a walk, the paws stay planted as the body passes over them, then lift and reach forward. Reverse slowly to watch the cat turn as the ball passes. A fast sweep becomes a bounding run. |
| Hover over a standard Windows wait or working cursor | The cat chases its tail, sits briefly and chases again. Custom in-app spinners do not change the Windows cursor. |
| Leave the pointer still | Sitting starts after 3 seconds. The cat stretches around 6 seconds, lies down after 10 and sleeps after 30. Nudge the mouse to see it wake and stretch. A longer move takes it straight into a walk or run. |
| Click left, right, then middle | One paw, the other paw, then both. The underlying app still gets the click. |
| Hold the left button and drag | The chosen drag ball rolls on a cord behind the cat until release. |
| Scroll up or down | Down folds into a forward somersault. Up runs the poses in reverse. Keep scrolling to roll faster while tucked. Stop to finish the turn and stand. |
| Shake side to side or up and down | Four short strokes in about half a second cause a wobble followed by a purring turn with a heart. Broader, faster strokes cause a spin, fall and recovery. |
| Change Windows master volume or mute | A MEOW! bubble appears. The synthesized meow respects mute, output level and the Sound toggle. Rapid changes are rate-limited. |
| Right-click the tray icon | Try Small, Normal, Large, Black, Orange, Custom, White outline, Sound and Test meow. The outline toggle only changes the cat. The click marker stays visible. Preferences persist across launches. |

The overlay is transparent, click-through and non-activating. Try selecting text or clicking a small target on each display, especially across different scale factors. A display edge may crop part of the cat. The dot stays at the pointer. Exclusive full-screen games, secure desktops, hidden or locked game cursors, and other cursor utilities can affect visibility. Pause before using a conflicting application.

## Typing and recording on Windows

**Move aside in text boxes** is on by default. Click an editable field in another app or use Tab to focus it. By default the cat walks from its current position to the lower-right corner of the active window's monitor and sits above the taskbar. Your chosen pointer ball stays at the mouse. Use its centre to click and select text.

Click outside the field or close it. The cat runs back to the ball and follows it even if you move the mouse during the run. Try clicking outside halfway through the walk to see the cat turn around. Turn off **Move aside in text boxes** in the tray menu to keep the cat beside the ball.

On a separate thread, PointCat checks the focused control's editability, screen bounds and caret state. It never reads typed text, selected text or keystrokes. Custom editors that expose no accessible editing state or caret may be missed. If an editor doesn't expose its bounds, the cat returns when the field loses focus.

**Recording mode (OBS)** is off by default. Enable it in the PointCat tray menu if recordings show a white arrow over the ball. It temporarily supplies the small ball as the standard cursor image for recorders that composite the pointer separately. The animated cat stays on the desktop. This setting stays on until you turn it off. It does not start a recording or change OBS settings.

For OBS, start with **Display Capture** and cursor capture enabled to include the compact popup cat. If the recording still contains an extra arrow, disable **Capture Cursor** or **Show Cursor** under that source's **Properties**. This can omit the cursor on Windows popups. Check a short test recording before recording a full session.

## Start, taskbar popups and screen snipping

Open Start, Notifications or Quick Settings and move slowly across the Wi-Fi and volume controls. Try a faster pass in the opposite direction. When Windows draws a panel above the desktop overlay, PointCat animates a compact version of the cat using the active standard arrow, hand, text or crosshair cursor. Its stride and direction respond to mouse movement. The centre of the ball remains the click point. Moving off the panel returns to the full desktop animation. Press **Ctrl+Alt+C** to restore the Windows pointer at any time.

Apps with private cursors can display their own pointer. A capture tool can freeze the desktop when selection starts or omit the pointer from the saved screenshot. PointCat does not capture, inspect or edit screenshots.

![General settings and About PointCat](screenshots/about.png)

## Windows safety and privacy

- PointCat registers a single Windows hotkey and a mouse-only Raw Input sink. It does not record keystrokes, save pointer history or capture microphone audio.
- The packaged HTML, JavaScript, vector artwork and synthesized sound are local. PointCat has no remote service, analytics, update client or telemetry. The project and profile links in About open your default browser only when selected. WebView2 is a separately maintained Windows runtime.
- Preferences are in `%APPDATA%\local.pointcat.desktop\settings.json`. Closing the app and deleting this file resets the cat, both balls and sound. Windows startup is a separate tray option.
- Windows cursor files and saved scheme settings stay intact. Popup and recording modes change the active system cursor shape in memory, which can also affect other apps using that shape. The watchdog keeps a copy of the original shape and restores it on leaving these modes, pause, lock, suspend, shutdown or a missed 1.2-second heartbeat. If the helper dies after receiving native cursor art, the controller reloads the saved scheme. This may reset temporary changes made by another cursor utility.
- The controller restores cursor visibility if the watchdog dies or the renderer stops checking in. While locked, suspended or with the display off, the pointer is restored and heartbeat expiry is paused. Waking resets the clock. If the helper exits, a new watchdog must signal readiness before the cursor can be hidden again. There are at most three restarts in any 60 seconds. A fourth failure stops PointCat with the pointer restored. If the hotkey cannot be registered, startup stops before hiding the cursor.
- To test recovery, use Task Manager > Details and enable the Command line column. End **only** the main `pointcat.exe` without `--watchdog`. The helper should restore the pointer and exit. Avoid killing the entire process tree. No software can guarantee cleanup if both processes are terminated simultaneously or Windows itself stops responding.
- If needed after closing all copies, run `.\pointcat.exe --restore-cursor` in PowerShell from the executable folder. For the installed copy press Win+R and enter `"%LOCALAPPDATA%\Programs\PointCat\pointcat.exe" --restore-cursor`.

## Windows session diagnostics

The app and helper write separate UTC logs in `%LOCALAPPDATA%\PointCat\logs\app.log` and `watchdog.log`. Each log records timestamps, process IDs, lock/unlock, display power, suspend/resume, cursor state changes, exits and recovery. They rotate on launch above 1 MiB. An externally killed process cannot log its own exit. The controller logs the watchdog exit code when Windows supplies it. These files stay on this machine.

To try the fix, let Windows lock or turn off the display, wake it and sign back in. PointCat should return automatically unless you paused it yourself. If it stops, compare events by timestamp and PID in the two logs. Ctrl+Alt+C should still work after waking.

## Build from source

PointCat uses Tauri 2, Rust and HTML Canvas. The frontend lives in `ui/` and needs no bundler. Choose [Windows](#windows-build-and-tests), [Linux](#linux-build-and-tests) or [macOS](#building-on-macos).

## Linux build and tests

On Ubuntu 24.04 install stable Rust via [rustup](https://rustup.rs/) and the packages below. The [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) cover other distributions.

```sh
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev libgtk-3-dev libatspi2.0-dev libx11-dev libxi-dev libxfixes-dev pulseaudio-utils zip squashfs-tools desktop-file-utils xvfb dbus-x11 xauth xdotool xcompmgr openbox
cargo fetch --locked --manifest-path src-tauri/Cargo.toml --target x86_64-unknown-linux-gnu
cargo test --release --manifest-path src-tauri/Cargo.toml --locked --offline
cargo build --release --manifest-path src-tauri/Cargo.toml --locked --offline
bash tools/test-linux.sh
bash tools/package-linux.sh --skip-build
```

The Linux test runs on a private Xvfb display. It checks exact tracking near screen edges, the emergency toggle, watchdog replacement and release after a stall, a second launch, parent failure and simulated Wayland transport. To create an AppImage as well, set `APPIMAGE_RUNTIME` to a verified [AppImage type 2 runtime](https://github.com/AppImage/type2-runtime/releases) for x86-64 before packaging. The runtime SHA-256 for this build was `617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46`.

## Windows build and tests

Use 64-bit Rust on Windows, the Windows SDK, WebView2 and PowerShell. This workspace uses the Rust GNU host and the portable 64-bit WinLibs compiler in `src-tauri\target\mingw64\bin`. The build script also accepts a compatible compiler on PATH. Keep the local toolchain outside the Cargo target directory if you plan to run cargo clean.

On a machine with rustup and Scoop, run these commands once from the repository root.

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup override set stable-x86_64-pc-windows-gnu
scoop install mingw-winlibs
cargo fetch --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-gnu
```

Run from the source folder with the dependency cache available. Close the build you intend to replace.

```powershell
.\build.ps1 -Test
node tools/test-motion.cjs
.\build.ps1 -Release
.\package.ps1 -SkipBuild
```

For a desktop regression test, quit PointCat and run `.\tools\test-settings-pointer.ps1` on an unlocked screen. Leave the mouse still while it checks the cursor inside Settings, outside, after closing and on reopening. It moves the mouse without clicking and checks the marker against the plain Settings sidebar. Run `.\tools\measure.ps1` separately to measure CPU and memory for the controller, watchdog and WebView2 processes.

The session test simulates lock and resume for its own instance, then stops its own watchdog once to verify recovery. Run `.\tools\test-session.ps1 -WithSettings -Exe .\src-tauri\target\release\pointcat.exe` to include the Settings window in this test.

The Node test uses built-in modules only. Node is optional for packaging. The Windows Installer COM API and makecab produce the MSI locally. The executable and loader are under `src-tauri\target\release`. The setup EXE, MSI and portable ZIP are under `dist`. Use `.\build.ps1` without switches for a debug build. The reference videos are never bundled.

To package an existing MSI, run `.\tools\package-setup.ps1 -PackageDirectory .\dist`. The script uses the 64-bit .NET Framework compiler and verifies the embedded MSI against the original SHA-256. The **Build Windows setup EXE** workflow accepts the published MSI checksum, tests installation and removal on a fresh Windows runner and saves the tested EXE.

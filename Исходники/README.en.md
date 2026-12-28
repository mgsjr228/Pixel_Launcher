# Pixel Launcher 5.1.2 for Windows x64

[Русский](README.md) · [GitHub releases](GITHUB.md)

Pixel Launcher is a native Rust and Win32 desktop companion with a dock, quick settings, Start, an island, and Pixel Files. The interface is in Russian. It runs on Windows 10 and 11 x64. Wallpaper, desktop icons and Explorer remain under Windows control.

## Changes in 5.1.2

* Exit an older running dock before installing. Setup checks for an active copy and waits for the new dock window. It recognizes a versioned installation even if its original filename becomes available again. Opening the same executable twice still brings up its settings. Sign-in startup stays quiet.
* Start keeps its row layout between frames, groups high-frequency touchpad input and refreshes the layout after searches and edits. The dock leaves its animation timer once the hover settles.
* Unrecognized Pixel.Start data is preserved. To move sign-in startup between portable copies, turn it off in the older one first.

## Installation

* Close any previous launcher using its menu. Download **Pixel-Launcher-Setup.exe** from Releases and choose **Установить**. Setup writes a verified copy to your desktop, avoids filename collisions and launches it.
* On a fresh installation the dock starts at sign-in. The per-user Startup folder contains one **Pixel Launcher.lnk** shortcut with the `--login` argument. Settings stay closed. Change this under **Настройки → Док → Запускать вместе с Windows**. Other shortcuts are left intact.
* By default a fresh installation temporarily hides the selected display’s Windows taskbar once the dock is visible and the watchdog reports ready. Other displays keep their taskbars. Windows auto-hide takes precedence. Change this under **Настройки → Док → Только док Pixel**. Exiting restores the taskbar. If necessary, run the matching executable with `--restore`. The existing local profile directory remains `%LOCALAPPDATA%\Pixel Desktop` for upgrade compatibility.
* To uninstall, close file windows and run the matching setup again. Confirm **Удалить** twice. Setup requests an orderly exit, removes its own Startup shortcut and verified EXE, and keeps settings. Turn off sign-in launch before manually moving or deleting a portable copy.
* For portable use, keep **Pixel.portable** beside **Pixel Launcher.exe**. Its profile lives in the same directory. Portable use leaves sign-in launch off unless you enable it. Back up Pixel.settings, Pixel.Start, Pixel.pins, Pixel.tasks and Pixel.updates privately. Never publish a working profile.

## Controls

* Press either Win key to toggle Start. Existing Windows shortcuts remain available. Right-click a dock icon to pin or unpin. Hold to reorder. Other icons make room within the same width and preview the new order. Hold magnification is capped at 15%. Dock scale remains adjustable from 65% to 150%. Dock changes save immediately, including an empty list. If Pixel.settings is lost, Pixel.pins can restore the order. Start pins are separate. System and Microsoft-identified applications are available by typing a search query.
* Approach the top-right area to open quick settings when the top bar is hidden. Select the pencil to edit. Drag the right handle to change width, the bottom handle to change height, or the corner to change both. Other tiles move into place while the panel retains its dimensions. Tile sizes range from 1×1 to 4×2.
* Right-click the nine-dot button for settings. **Настройки → Профили → По умолчанию** restores the factory appearance and controls. This keeps personal pins, monitor choice, tasks and Startup settings. Windows reduced motion is respected.

## Build, verify and publish

Use stable Rust with the x86_64-pc-windows-msvc toolchain, MSVC Build Tools, and the Windows SDK. Run these commands in PowerShell from the source directory.

```powershell
.\build.ps1 -Installer
.\tests\test.ps1 -Scroll
```

The standalone installer is in installer/out. The optional scroll test drives off-screen native windows. Use an optimized QA build for performance measurements. To share a release, upload the clean source tree to the existing repository, create a GitHub release for tag **v5.1.2** and attach **Pixel-Launcher-Setup.exe**. Keep the existing repository address, publisher public key and **PixelDesktop.update** asset name for older clients. Only include that update asset after signing the matching build with the existing private key via tools/SignRelease.ps1. Keep private keys outside the repository. Without the signed asset, distribute the installer manually. Auto-update can be disabled under **Настройки → Обновления**.

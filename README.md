<img src="icon.svg" alt="" width="96" height="96">

# TizenForge Launcher

Choose what you see when you press **Home**. Keep favorite apps on the dock. Press **Down** for the Library, live TV and connected HDMI devices. Launcher works offline and leaves playback history inside each app.

![Five favorite apps sit in a row over a moonlit lake. The top bar shows the time. A white frame marks SmartTube as selected.](docs/home.jpg)

*The pictures show example data. App names and icons belong to their owners.*

## Use Launcher on its own

Use a Linux PC and the [TizenForge CLI](https://github.com/TizenForge/tizenforge#getting-started). Enable Developer Mode, then install Launcher. The first install asks for the TV address and checks the TV.

```sh
tizenforge install launcher
```

This needs no root and does not change your Home screen. Open Launcher from the app list of the TV.

To open Launcher with the **Home** button, you need root. With [SSH (Root)](https://github.com/TizenForge/sshd#install) on the TV, run these commands.

```sh
tizenforge install python3
tizenforge home set launcher
```

Without root, `tizenforge home set --boot launcher` changes only the app that the TV opens at its start. It needs the packages `ssh-user` and `python3`.

Samsung Home stays installed and Samsung services keep running. On the Samsung S90C with Tizen 7.0, we tested Launcher alone with System removed.

- Launcher as the Home app opened automatically after a TV restart. The **Home** button also opened it.
- When Launcher stopped, it stayed closed until we pressed **Home** once. The menu had no **Uninstall** option without System.

The [full setup](https://github.com/TizenForge/system) also starts services, handles recovery if Launcher stops and lets you uninstall apps on the TV. The setup normally uses root. It also works [without root](https://github.com/TizenForge/tizenforge/blob/main/docs/setup.md#set-up-without-root) with some limits. Installing Android apps from a PC does not require full setup.

## Restore Samsung Home

For a standalone installation, uninstall Launcher. If Launcher is your Home app, this first makes Samsung Home the Home app again.

```sh
tizenforge uninstall launcher
```

To keep Launcher installed, run `tizenforge home set samsung` instead.

If you used full setup, follow its [removal guide](https://github.com/TizenForge/tizenforge/blob/main/docs/setup.md#remove-tizenforge).

## Using the remote

| On the dock | Action |
|---|---|
| Left or Right | Move between favorites. Both ends wrap. |
| OK | Open an app or switch to a device. |
| Hold OK | Move a favorite or remove it from Home. Hold for 800 ms. |
| Down | Open the Library. Back or Up from the top row returns to the same favorite. |
| Up, OK | Open Settings. |
| Double Home with System | Show running apps. OK resumes one. Hold OK on one to close it. |

The launcher plays the navigation sounds of the TV. The sound feedback setting of the TV switches them off.

On first launch, the dock suggests up to five installed apps. Open **Settings → Choose favorites** to select several at once. Press **Back** to save.

Hold **OK** in the Library to open the menu.

- Add an app to Home, move it, hide it or put it in a folder. Moving an app sets the sort order to **Your order**.
- Rename a folder or HDMI input. You can also move a folder or ungroup its apps.
- Choose **Show banner** or **Show icon** when both pictures are available. Older wrappers have only a banner.
- Open **App info** for the version, app ID and package ID.
- Uninstall shows only when System is on the TV. System asks for confirmation before removing an app outside the TV firmware.

The Library shows five firmware apps: Apps, YouTube, My Contents, E-Manual and Samsung Home. The TV also has more than 100 internal firmware apps, such as tests and hotel tools, and the launcher does not list them. Samsung Home has the other apps of the TV. The Library also shows the tuner when the TV lists it and HDMI ports with a connected device. The device name comes from the TV. A shortcut belongs to its port, so it stays on Home when the device disconnects. Give it your own name to keep the label too.

## Appearance

![Settings on the right, with the wallpaper, the layout, the favorites, the tile size and the clock. On the left, a small picture of the screen shows each change at once](docs/settings.jpg)

Choose one of 20 built-in wallpapers or add your own. You can also change the layout, the number of tiles per row and the clock. The small screen on the left shows each change at once.

[Settings, wallpapers and files](docs/settings.md) describes the layouts, the Preferences and System pages, the Home app, the wallpapers and the settings file.

## Build

To build Launcher from this checkout, use Nix on Linux. For a packaged build, follow [Use Launcher on its own](#use-launcher-on-its-own).

1. Run `nix build`.
2. Run `tizenforge install result/io.github.tizenforge.launcher.tpk`.
3. To make the launcher the Home app, run `tizenforge home set launcher` with root, or open Settings → System → Home app. [Home app](docs/settings.md#home-app) describes this row.

## More

- [Design](docs/design.md): the navigation and layout rules of the installed version.
- [Settings, wallpapers and files](docs/settings.md): the layouts, the settings pages, the Home app, the wallpapers and `launcher.conf`.
- [Development](docs/development.md): the source layout, the preview, the package, the calls to TizenForge System and the debug files.

> Most of the code and the documentation in this repository were written with AI tools.

## License

Copyright (C) 2026 TizenForge contributors.

This program is released under the [GNU General Public License v3.0](LICENSE) (GPL-3.0-only). The 20 built-in SVG wallpapers in `ui/wallpapers/` are original artwork for TizenForge Launcher. The same GPL-3.0-only license applies to them.

TizenForge is an independent project. Samsung, Google and The Linux Foundation do not make, approve or support it. Samsung is a trademark of Samsung Electronics Co., Ltd. Tizen is a trademark of The Linux Foundation. Android and Google Play are trademarks of Google LLC. Other names are trademarks of their owners.

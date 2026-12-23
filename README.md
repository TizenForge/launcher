<img src="icon.svg" alt="" width="96" height="96">

# TizenForge Launcher

Choose what you see when you press **Home**. Keep favorite apps on the dock. Press **Down** for the Library, live TV and connected HDMI devices. Launcher works offline and leaves playback history inside each app.

![Five favorite apps sit in a row over a moonlit lake. The top bar shows the time. A white frame marks SmartTube as selected.](docs/home.jpg)

*The pictures show example data. App names and icons belong to their owners.*

## Use Launcher on its own

Use a Linux PC and the [TizenForge CLI](https://github.com/TizenForge/tizenforge#getting-started). Enable Developer Mode, then check the TV and install Launcher.

```sh
tizenforge check
tizenforge install launcher
```

When the CLI offers to use Launcher as your Home screen, answer **y** to switch. Answer **n** to keep your current Home screen. Launcher stays installed either way. You can switch later with `tizenforge home set launcher`.

Samsung Home stays installed and Samsung services keep running. On the Samsung S90C with Tizen 7.0, we tested Launcher alone with System removed.

- Selecting Launcher as Home, updating it with `tizenforge install <file>` and switching back to Samsung Home all worked without root.
- Launcher opened automatically after a TV restart. The **Home** button also opened it.
- When Launcher stopped, it stayed closed until we pressed **Home** once. The menu had no **Uninstall** option without System.

The [full setup](https://github.com/TizenForge/system) also starts services, handles recovery if Launcher stops and lets you uninstall apps on the TV. The setup requires root, because it also installs the root helpers of System. System [works without them](https://github.com/TizenForge/system#root-helpers) with some limits. Installing Android apps from a PC does not require full setup.

## Restore Samsung Home

For a standalone installation, switch Home back before uninstalling Launcher.

```sh
tizenforge home set samsung
tizenforge uninstall launcher
```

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

The screen on the left shows your actual layout. Use Left and Right on a setting to see changes immediately. You can choose one wallpaper, or let the launcher rotate through all wallpapers. The launcher has 20 built-in wallpapers, and you can add your own. You can also show five to seven tiles per row. The time shows in the top bar in 24-hour format, and you can choose a large clock with the date or no clock. The top bar also shows the network: the WiFi strength, Ethernet, an animation while the WiFi connects, or a crossed icon without a network. Left from the gear selects the network icon, and OK on it opens Samsung's network setup.

The Grid layout opens straight into the Library. Up from the first row selects Settings. This layout has no Choose favorites, and Settings → Preferences holds the Library sort in both layouts. Your pins are still there when you switch back to Dock.

[Settings, wallpapers and files](docs/settings.md) describes the Preferences and System pages, the Home app, the wallpapers and the settings file.

## Install

To build Launcher from this checkout, use Nix on Linux. For a packaged build, follow [Use Launcher on its own](#use-launcher-on-its-own).

1. Run `nix build`.
2. Run `tizenforge install result/io.github.tizenforge.launcher.tpk`.
3. To make the launcher the Home app, run `tizenforge home set launcher`, or open Settings → System → Home app. [Home app](docs/settings.md#home-app) describes this row.

## Android apps and games

The launcher has no Android code and does not know about games. ATL makes each Android app a Tizen package of its own, and the package ID is the Android package name. [retro](https://github.com/TizenForge/retro) makes each retro game a Tizen package of its own, `io.github.tizenforge.rom.<id>`. The launcher shows these apps in the Library and starts them with app_control, as it starts other apps.

## More

- [Design](docs/design.md): the navigation and layout rules of the installed version.
- [Settings, wallpapers and files](docs/settings.md): the settings pages, the Home app, the wallpapers and `launcher.conf`.
- [Development](docs/development.md): the source layout, the preview, the package, the calls to TizenForge System and the debug files.

> Most of the code and the documentation in this repository were written with AI tools.

## License

Copyright (C) 2026 TizenForge contributors.

This program is released under the [GNU General Public License v3.0](LICENSE) (GPL-3.0-only). The 20 built-in SVG wallpapers in `ui/wallpapers/` are original artwork for TizenForge Launcher. The same GPL-3.0-only license applies to them.

TizenForge is an independent project. Samsung, Google and The Linux Foundation do not make, approve or support it. Samsung is a trademark of Samsung Electronics Co., Ltd. Tizen is a trademark of The Linux Foundation. Android and Google Play are trademarks of Google LLC. Other names are trademarks of their owners.

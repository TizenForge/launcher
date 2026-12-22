<img src="icon.svg" alt="" width="96" height="96">

# TizenForge Launcher

> Most of the code and the documentation in this repository were written with AI tools.

The launcher opens Tizen apps, Android apps packaged by ATL, live TV and connected HDMI devices. You choose what stays on the dock. The launcher keeps playback history inside the apps and needs no internet connection.

![The launcher on the TV: a lake at night as the wallpaper, a large clock with the date, and a row of five apps. SmartTube has a white frame, because it has the focus](docs/home.jpg)

*The pictures show example data. App names and icons belong to their owners.*

To install it, run `tizenforge setup`. The [setup guide](https://tizenforge.github.io/setup.html) shows the steps.


## Using the remote

| On the dock | Action |
|---|---|
| Left or Right | Move between favorites. Both ends wrap. |
| OK | Open an app or switch to a device. |
| Hold OK | Move a favorite or remove it from Home. Hold for 800 ms. |
| Down | Open the Library. Back or Up from the top row returns to the same favorite. |
| Up, OK | Open Settings. |
| Double Home | Show running apps. OK resumes one. Hold OK on one to close it. |

The launcher plays the navigation sounds of the TV. The sound feedback setting of the TV switches them off.

On first launch the dock suggests up to five installed apps. Use **Settings → Choose favorites** to select several at once. Back saves the selection. You can also hold OK in the Library to add an app to Home, move it, add it to a folder or hide it. A move in the Library changes the sort to Your order. Hold OK on a folder to move it, rename it or ungroup its apps. You can rename an HDMI input. Each tile shows the icon and the name of the app. When an app also has a banner, "Show banner" puts the banner on its tile, and "Show icon" puts the icon back. Older wrappers have only a banner, so their tiles show it and the menu does not have this entry. "App info" shows the version, the app ID and the package ID, so you can tell two apps with the same name apart. For each app that is not part of the TV firmware, the menu also has "Uninstall". This needs TizenForge System, which asks you on the TV before it removes the app.

The Library shows five firmware apps: Apps, YouTube, My Contents, E-Manual and Samsung Home. The TV also has more than 100 internal firmware apps, such as tests and hotel tools, and the launcher does not list them. Samsung Home has the other apps of the TV. The Library also shows the tuner when the TV lists it and HDMI ports with a connected device. The device name comes from the TV. A shortcut belongs to its port, so it stays on Home when the device disconnects. Give it your own name to keep the label too.

## Appearance

![Settings on the right, with the wallpaper, the layout, the favorites, the tile size and the clock. On the left, a small picture of the screen shows each change at once](docs/settings.jpg)

The screen on the left shows your actual layout. Use Left and Right on a setting to see changes immediately. You can choose one wallpaper, or let the launcher rotate through all wallpapers. The launcher has 20 built-in wallpapers, and you can add your own. You can also show five to seven tiles per row. The time shows in the top bar, and you can choose a large clock with the date or no clock. The top bar also shows the network: the WiFi strength, Ethernet, an animation while the WiFi connects, or a crossed icon without a network. Left from the gear selects the network icon, and OK on it opens Samsung's network setup.

The Grid layout opens straight into the Library. Up from the first row selects Settings. This layout has no Choose favorites, and Settings → Preferences holds the Library sort in both layouts. Your pins are still there when you switch back to Dock.

[Settings, wallpapers and files](docs/settings.md) describes the Preferences and System pages, the Home app, the wallpapers and the settings file.

## Install

1. Run `nix build`.
2. Run `tizenforge install result/io.github.tizenforge.launcher.tpk`.
3. To make the launcher the Home app, run `tizenforge home set io.github.tizenforge.launcher`, or open Settings → System → Home app. [Home app](docs/settings.md#home-app) describes this row.

## Android apps and games

The launcher has no Android code and does not know about games. ATL makes each Android app a Tizen package of its own, and the package ID is the Android package name. [retro](https://github.com/TizenForge/retro) makes each retro game a Tizen package of its own, `io.github.tizenforge.rom.<id>`. The launcher shows these apps in the Library and starts them with app_control, as it starts other apps.

## More

- [Design](docs/design.md): the navigation and layout rules of the installed version.
- [Settings, wallpapers and files](docs/settings.md): the settings pages, the Home app, the wallpapers and `launcher.conf`.
- [Development](docs/development.md): the source layout, the preview, the package, the calls to TizenForge System and the debug files.

## License

Copyright (C) 2026 TizenForge contributors.

This program is released under the [GNU General Public License v3.0](LICENSE) (GPL-3.0-only). The 20 built-in SVG wallpapers in `ui/wallpapers/` are original artwork for TizenForge Launcher. The same GPL-3.0-only license applies to them.

TizenForge is an independent project. Samsung, Google and The Linux Foundation do not make, approve or support it. Samsung is a trademark of Samsung Electronics Co., Ltd. Tizen is a trademark of The Linux Foundation. Android and Google Play are trademarks of Google LLC. Other names are trademarks of their owners.

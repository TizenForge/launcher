# Settings, wallpapers and files

This page describes the settings pages, the Home app, the wallpapers and the files of the launcher. The [README](../README.md) describes the use.

## Layout and top bar

The screen on the left shows your actual layout. Use Left and Right on a setting to see changes immediately. You can choose one wallpaper, or let the launcher rotate through all wallpapers. The launcher has 20 built-in wallpapers, and you can add your own. You can also show five to seven tiles per row. The time shows in the top bar in 24-hour format, and you can choose a large clock with the date or no clock. The top bar also shows the network: the WiFi strength, Ethernet, an animation while the WiFi connects, or a crossed icon without a network. Left from the gear selects the network icon, and OK on it opens Samsung's network setup.

The Grid layout opens straight into the Library. Up from the first row selects Settings. This layout has no Choose favorites, and Settings → Preferences holds the Library sort in both layouts. Your pins are still there when you switch back to Dock.

## Settings pages

Settings → Preferences holds the Library sort, the time format, and the motion and double Home options. "Row ends" sets where Left and Right go at the end of a Library row: to the next row, or to the other end of the same row. When some apps are hidden, it also shows Hidden apps. Hold OK on an app there to show it in the Library again. Back returns to Preferences. Settings → System holds the Home app, the import and export of the launcher file, and the version of the launcher. The Library shows the HDMI inputs, because the TV has no source list that another app can open.

## Home app

The row "Home app" in Settings → System shows the app that the Home button opens. OK on the row opens the TizenForge app, which has a page to choose the Home app and the services of the TV. The launcher itself does not change the Home app. Without TizenForge System the row is disabled, and a text at the top of the page tells why.

When another app is the Home app and you leave it with no other app in front, the launcher opens. To leave a Home app at another time, hold Home for 3 seconds. This opens Samsung Home and ends the Home app. It needs the root helpers of TizenForge System, and Startup as the Home app of the TV. You can open the launcher from there.

TizenForge System opens the launcher again after it ends. It selects Samsung Home only when the launcher ends three times in a row within 60 seconds of its start. An update of the launcher starts a new count. After such a change the launcher shows a notice when the settings open, until the launcher is the Home app again.

## Wallpapers

Open **Settings → Wallpaper**, and press Left or Right on the first row to choose a wallpaper. The row shows the 20 built-in wallpapers first, then your wallpapers. The built-in wallpapers work offline. The default wallpaper is Blue Hour. **Rotate wallpapers** goes from the current wallpaper to the next one after the time in **Change every**, through the built-in wallpapers and yours. If you choose a wallpaper, the rotation continues from it. The rows under **Picture** show only for your wallpapers, and only if they change the current one. A picture with the shape of the screen has only a zoom, and its position after a zoom.

The launcher keeps its wallpapers in `data/wallpapers`. Settings → Wallpaper → Add wallpaper from link downloads a JPEG, PNG or WebP wallpaper over HTTPS. A link can also give a text file with one wallpaper link on each line. The launcher saves that list in `data/wallpaper-list` and not in `launcher.conf`, because a link can contain a secret. Refresh wallpaper list downloads the list again, and it removes a wallpaper of the list only after a complete refresh. A picture in the top folder of a USB stick or in `<USB>/tizenforge/wallpapers` shows under USB in Settings → Wallpaper, and the launcher copies it into its wallpapers when you choose it. A wallpaper can have at most 16 MiB and 16 megapixels, and all wallpapers together at most 512 MiB. Forget wallpaper list and the removal of a wallpaper ask you first. Forget wallpaper list keeps the wallpapers.

## Settings file

The launcher keeps its settings in `launcher.conf` in the data folder. Each line is a key, a space and a value. In the keys `position`, `rotation`, `folder`, `name` and `used`, tabs separate the fields of the value. The knobs are `wallpaper`, `framing` (`fit` or `fill`), `position` (horizontal and vertical percent), `zoom` (100 to 200 percent), `rotation` (minutes for each wallpaper, and the Unix time of the last change if the rotation is on), `layout` (`shelf` is the Dock), `size`, `clock-size`, `clock`, `motion`, `sort`, `switcher` and `row-end` (`next` or `same`). The launcher ignores unknown keys. The key `banner` names an app that shows its banner in place of its icon. The keys `favorite`, `order`, `hidden`, `banner`, `folder`, `name` and `used` can occur more than one time. Only an HDMI input or the tuner has a `name`. The launcher writes a temporary file and then renames it. If the launcher cannot read the file, it moves the file to `launcher.conf.bak` and starts with the default settings. If it cannot move the file, it does not save its settings, so the file stays. Settings → System → Export writes the file to `<USB>/tizenforge/launcher.conf`, and it asks before it replaces a file. Settings → System → Import reads it. Import asks first, because it replaces your layout, and it keeps your old settings in `launcher.conf.bak`.

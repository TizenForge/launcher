# Development

This page is for work on the launcher. The [README](../README.md) describes the use.

## Source layout

| File | Contents |
|---|---|
| `src/lib.rs` | The entry point, the app events and the key mapping |
| `src/home.rs` | Navigation, focus, device discovery, menus and settings pages |
| `src/apps.rs` | Apps and devices, favorites, Library and folders |
| `src/settings.rs` | The settings file `launcher.conf` |
| `src/service.rs` | The requests to TizenForge System: the Home app, the removal of an app and the end of an app. It uses the crate [`tizenforge-system-client`](https://github.com/TizenForge/system/blob/main/crates/tizenforge-system-client) of system |
| `src/controls.rs` | App launch and switcher actions, TV source discovery and selection, navigation sounds |
| `src/icon.rs` | The decode of an icon, its logo and the colour of its tile, and the mean colour of a picture |
| `src/wallpaper.rs` | The built-in SVG wallpapers, the saved wallpapers, the rotation, the framing of a wallpaper, and the accent of each wallpaper |
| `src/saved.rs` | Wallpapers and wallpaper lists by link, and USB copies in `data/wallpapers` |
| `src/download.rs` | The HTTPS download with its size and time limits |
| `src/models.rs`, `src/clock.rs` | The Slint models and the clock text |
| `ui/` | `home.slint` is the window. `parts.slint` has the tokens and shared parts, `card.slint` the tile, `dock.slint` the favorites row, and `wallpapers/` the built-in SVG wallpapers |
| `preview/` | The desktop preview and the isolated TV run |

## Preview

The desktop preview runs the Slint UI and Rust controller with fixture apps and a simulated HDMI device. Each line in `preview/scenes.txt` describes settings and a sequence of remote presses. The renderer uses Xvfb and FemtoVG. Keep local artwork in `target/`. A file `<name>-icon.png` beside `<name>.png` gives the app a square icon and a banner.

```sh
preview/fixtures.py target/preview/fixtures --icons path/to/icons --usb path/to/light.jpg path/to/busy.jpg
preview/run target/preview/fixtures target/preview/desktop home library settings console crowded-end
```

A TV run needs SSH (Root) on the TV, with your PC paired. Build in the dev shell and pack a separate test ID. This does not change the installed `io.github.tizenforge.launcher`.

```sh
nix develop -c cargo build --release
mkdir -p target/preview/pack
nix run .#preview-pack -- "$PWD/target/armv5te-unknown-linux-gnueabi/release/libtizenforge_launcher.so" "$PWD/target/preview/pack"
TV_HOST=<TV address> tizenforge lock -- preview/tv target/preview/pack/org.tfpreview.launcher.tpk target/preview/tv "screenshot,down,1,screenshot,back,up,enter,1,screenshot"
```

`preview/tv` refuses to replace an existing preview package. On exit it removes the temporary package and verifies the Home selection and any installed Home binary and configuration hashes. The preview has its own prefix. It can read the Home app from the installed System, but System refuses its requests to close or remove apps.

## Package

`lib.package { prefix }` builds the package `<prefix>.launcher.tpk` with `lib.nativeApp` of the flake input `loader` (`tizenforge/loader`). The flake gives the platform crates to `lib.nativeApp` with `platform`. The Home app `<prefix>.launcher` loads `libtizenforge_launcher.so` from `res/app`. The fonts are Lexend Deca Light, Regular and SemiBold in `res/app/fonts`.

`TizenForge.Loader.dll` starts the ELF loader `libtfloader.so`. The ELF loader loads the main library and calls `tizenforge_app_main`, which the macro `tizenforge_app::app_main!` makes. `slint::run_event_loop` runs the UI, and `tizenforge_slint::on_app_event` delivers app events. `Event::AppControl` and `Event::RaiseRequested` read the installed apps again and show the home screen. The launcher connects to TizenForge System when Settings or the menu of a tile opens for the first time. `Event::MessageReceived` gives the answers of TizenForge System. Without a change the launcher draws no frames and waits. A thread decodes the icons, and the UI shows each icon when it is ready. Slint animates focus and scrolling. Wallpaper decoding runs off the UI thread.

The packages of this flake have the prefix `io.github.tizenforge`, so an install of one replaces the launcher on the TV. Another flake can give its own prefix to `lib.package`.

## Home app

The row "Home app" in Settings → System shows the reply of TizenForge System (`<prefix>.system`, port `tf.system.v1`) to `Home`. When the TV has no service with the prefix of the launcher, the launcher uses the System that it finds on the TV by its metadata. The launcher reads the status and the Home app when Settings opens and waits 4 s for an answer. OK opens the TizenForge app, `<system ID>.settings`. That app sends the change to System, so the launcher has no code for it.

## Drawing cost

The first start after an install links the GL programs. Later starts read them from the cache folder.

The drop shadows of the tiles keep one size, blur and colour, and `transform-scale` and `opacity` animate the focus. FemtoVG blurs a shadow again each time that one of these values changes. With an animated size and blur, one frame needed 7 to 11 ms, and some frames were late.

## Home at boot

The key `db/appfw/is_root_cold_boot` must be 2. With the value 1, `launch_root_app.sh` starts a non-web Home about 1 s into the boot, and the .NET host dies before C# `Main`. With the value 2, app-boot-manager starts `db/appfw/home_appid` later, as it does for a web Home. The Home write sets the key from the app type again, so `HomeApp::set` of `tizenforge-packages` sets the key to 2 after the Home write.

The manifest sets `http://samsung.com/tv/metadata/use.network` to `false`. The installer then writes `is_network=0` to the `widgetinfo` table. AMD starts Home before the WiFi connects. For a foreground launch of an app with `is_network=1`, AMD finds no default gateway and shows the "No Network Connection" dialog.

## Network icon

`memory/dnet/status` gives WiFi or Ethernet. `memory/dnet/wifi` stays 1 while the WiFi is on without a network, for example when no saved network connects automatically. Thus the icon shows a connect only while the operstate of the wireless interface is `up` or `dormant`. The net-config of the TV sets `memory/wifi/strength` to 0 a short time after a connect, so the launcher reads the level in dBm from `/proc/net/wireless`.

## Log and debug files

The files are in the data folder `/opt/usr/home/owner/apps_rw/<prefix>.launcher/data/`.

- `<prefix>.launcher.log` holds the log of the launcher, and `host.log` holds the log of the host. The line `launcher: ready` gives the time and the CPU time of each startup step in milliseconds. A step with little CPU time waits for the system.
- Create the file `dump` to get the next frame in `frame.ppm`. The compositor capture does not show the GL window.
- Create the file `debug` before the start to get the frame times in the log. Each two seconds with frames give a line with the work for one frame and the late frames.

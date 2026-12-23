# Designing the launcher for a shared TV

A familiar remote sequence must work every night. Installing an app or finishing an episode must never move a favorite. One row of launch targets leaves space for a picture the household chose.

## What belongs where

| Place | Purpose | Rule |
|---|---|---|
| Dock | Go straight to a favorite | Keep the user’s order. The dock has only favorites. Down opens the Library. A key hint shows only in a mode where a key has another function, such as a move. |
| Library | Find an app or device | Include connected HDMI devices by name. Show only the firmware apps that a person can use. |
| Hold OK | Change the focused tile | Offer only the changes that apply to the tile on this screen. Home has Move and Remove from Home. The Library adds Add to Home, a folder entry and Hide. An app in a folder has Remove from folder, and Move to another folder only when another folder exists. Only an HDMI input has Rename, each app has App info, and each app that is not part of the TV firmware has Uninstall if the TV has TizenForge System. Show banner or Show icon shows only when the app has both pictures. OK opens a tile, so the menu has no Open. |
| Double Home | Switch tasks | Show running apps. OK resumes an app. Hold OK opens a menu with Close app, so a close is deliberate. The card disappears at once. The launcher asks the app to end, and the root helpers of TizenForge System end it with `SIGKILL` when it still runs after 2 seconds. A message shows only when the app still runs after that, for example without the root helpers. |
| Settings | Change how Home looks | Show the whole live screen beside the controls. |
| System | Manage the TV | Show the Home app and open the TizenForge app to change it, because the choice is for the whole TV. Keep the launcher file here. Samsung Home is an app in the Library, because it changes no setting. |

Apps own recommendations, playback history and resume points. The launcher has no content feed, provider database access or artwork requests. A shared screen reveals no episode titles when someone turns on the TV. Picture and sound settings stay in Samsung’s interface. A launcher-wide Game mode switch would change processing for other apps after Home leaves the foreground.

## Focus

- OK on an app waits for release so that a hold can open the menu. A keypress consumed by a page transition cannot launch the new selection on release.
- Down from any favorite opens the Library. Up from its first row and Back from the top level return to the same favorite. In Grid, the Library is Home, so it has no title and Up from the first row selects the gear.
- Left and Right wrap among the favorites. A long row scrolls when the selection approaches the end. An empty dock tells you to press Down for the Library.
- Device discovery runs off the UI thread. The selected Library item keeps its identity as results arrive. A menu, rename or move keeps its original snapshot. A pin follows its physical port even if the device disconnects. A device never pins itself.

## Picture and type

The interface uses a 1920 × 1080 canvas with 96 px horizontal margins. The favorites row and Library share the same 16:9 tiles and 32 px gutters. The grid scrolls in complete rows above the bottom margin. A position indicator appears only if there are more rows. TV viewing distance makes the white focus outline and the dark gap around it important on both light and dark wallpapers.

All tiles have one layout: the logo of the app on the left and its name in our font on the right. Banners have different type, margins and logo sizes, so a row of banners looks untidy. The name uses a size of 10.8% of the tile width. It gets smaller when its longest word or its second line does not fit. The face of a tile is one solid color from the icon, and it does not change with the wallpaper. When the icon has a square plate of one color, the face continues that color and the plate disappears. A white or pale plate stays a plate with round corners on a deep face, because a white tile glares between dark tiles. A shape of one color, such as a screen on a stand, is not a plate. A transparent logo gets a deep face, or a pale face when the logo is too dark for it. Other icons show whole, with round corners. An app without an icon gets the first letter of its name and a color that stays the same. Folders and HDMI inputs have a neutral face. HDMI tiles show a name and a port number. The clock uses Lexend Deca Light with a smaller AM or PM. A cached layer supplies the stencil needed for the largest glyphs on the S90C.

The user can choose the banner for each app. Then the banner fills the tile without a name. An app that has only a banner also shows it. A banner must be 16:9. On the 1920 × 1080 canvas, a Small tile is 219 × 123 px, a Medium tile is 261 × 147 px and a Large tile is 320 × 180 px. A focused tile is 18 px larger. The launcher keeps a picture at the size that the panel shows, at most 672 × 384 px. ATL puts the square icon, `<id>-icon.png`, beside the banner of the package. A TizenForge app with a tile packages both pictures in the same way.

The launcher decodes only the wallpaper that shows. The built-in SVG wallpapers have the size of the screen, so the framing applies only to your wallpapers. Settings hides each row that has no effect on the current wallpaper. The built-in wallpapers have no dark band behind the tiles, and Home puts no dark layer over a wallpaper. Each text on a wallpaper has a contrast of at least 4.5 to 1, also on a white wallpaper. The time in the top bar and the status icons share one dark plate. The large clock and its date have no plate, because a box cuts the wallpaper. A soft shade without an edge is behind them. The launcher measures the wallpaper there and uses the weakest shade that is sufficient. The large clock shows the date, and the top bar shows only the time. The colors, the text sizes and the controls come from `tizenforge-ui` of platform, and they do not change with the wallpaper. Settings scales the actual screen to 60% so changing the tile size, picture or clock previews the entire composition.

## Research

The research of 18 December 2026 compared other Home replacements and the comments of TV owners. These results guide the design.

- Ads, pushed content and lag are the most common complaints. Owners of Samsung TVs miss the old dock, because it was fast and did not cover the video.
- Popular [Projectivy setups](https://www.reddit.com/r/Projectivy_Launcher/comments/1h1nvi0/) have one row at the bottom, small cards without titles and only a clock. Some users cannot use long rows, so the grid is an option.
- Users of [AT4K](https://www.reddit.com/r/AndroidTV/comments/1qmj33v/) ask for a default Home switch that survives a restart, hidden apps, folders, a visible move mode and HDMI cards.
- [Free My TV](https://github.com/simbasjungles/free-my-tv) and [Plasma Bigscreen](https://plasma-bigscreen.org) open a switcher of the running apps from Home. Free My TV also restores the original Home after three crashes in five minutes.
- The launcher is a full screen app, so it covers a video that plays. A small window can stay over the video. On the S90C on 2026-12-22, a test window of 1728 × 200 px at `tizen_policy` notification level 40 got the keys, and the test video below it stayed visible and got no Pause. The level needs the privilege `window.priority.set`. A transparent window of 1920 × 1080 px hid the video. No test used the app of another vendor or an HDMI input.

## Checking changes

Use the [preview commands](development.md#preview). Review the launcher with a short and a full row, a bright wallpaper, the first and last pages of a crowded Library, the app switcher and both Settings layouts. On a TV check text rendering, focus after Back and device names. Desktop screenshots use simulated devices.

### S90C check, 20 December 2026

The test package used its own ID and data directory. The TV showed the tuner and one connected HDMI device in the Library. Scrolling past four rows kept the focused tile clear of the footer. Back returned to the dock. The Settings preview updated when the wallpaper changed.

A second run started with HDMI 3 pinned in the test configuration. The TV supplied the device name. OK dispatched the source request at 610.396 s and Wayland reported Pause at 610.550 s. The selected source was already HDMI 3 before the run, so the 154 ms covers only the handoff from Home. Switching between two physical devices and the time until a picture appears remain unmeasured.

Both runs removed the test package and verified the default Home selection and hashes of the installed launcher binary and settings. The isolated package had no paired System service, so these runs did not exercise privileged settings.

#!/usr/bin/env python3
"""Builds the fixture folder of the preview from app icons and wallpaper pictures.

use: fixtures.py <out> --icons <folder of PNG files> [--usb <picture>...]

"""
import argparse, pathlib, shutil

# The file name of an icon gives the label and the Android package of a fixture app. Other icons get their file name.
KNOWN = {
    "smarttube": ("SmartTube", "org.smarttube.stable"),
    "jellyfin": ("Jellyfin", "org.jellyfin.androidtv"),
    "moonlight": ("Moonlight", "com.limelight"),
    "newpipe": ("NewPipe", "org.schabi.newpipe"),
    "wholphin": ("Wholphin", "com.github.damontecres.wholphin"),
    "fdroid": ("F-Droid", "org.fdroid.fdroid"),
}
# Apps without an icon, and firmware apps.
PLAIN = [("retro", "Retro", "app"), ("com.samsung.tv.cobalt-yt", "YouTube", "tv"),
         ("com.samsung.tv.mycontents", "My Contents", "tv"),
         ("org.tizen.emanual-app", "E-Manual", "tv"), ("com.samsung.tv.store", "Apps", "tv"),
         ("com.samsung.tv.csfs", "Samsung Home", "tv"),
         ("com.samsung.tv.cobalt-app-test", "App", "tv")]
FAVORITES = ["smarttube", "jellyfin", "moonlight", "newpipe", "wholphin"]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--icons", type=pathlib.Path, required=True)
    parser.add_argument("--usb", type=pathlib.Path, nargs="*", default=[])
    arguments = parser.parse_args()
    out = arguments.out
    for folder in ("icons", "usb"):
        (out / folder).mkdir(parents=True, exist_ok=True)

    lines = []
    for icon in sorted(arguments.icons.glob("*.png")):
        label, android = KNOWN.get(icon.stem, (icon.stem.title(), None))
        shutil.copy(icon, out / "icons" / icon.name)
        lines.append(f"{icon.stem}\t{label}\t{android or '-'}\t{icon.name}\tapp")
    # A known app without an icon file gets a tile with its first letter.
    lines += [f"{name}\t{label}\t{android}\t-\tapp" for name, (label, android) in KNOWN.items()
              if android and not (arguments.icons / f"{name}.png").exists()]
    lines += [f"{name}\t{label}\t-\t-\t{kind}" for name, label, kind in PLAIN]
    (out / "apps.txt").write_text("\n".join(lines) + "\n")
    (out / "launcher.conf").write_text("clock 24\n" + "".join(f"favorite {name}\n" for name in FAVORITES))
    for picture in arguments.usb:
        shutil.copy(picture, out / "usb" / picture.name)

    print(out)


main()

# Ledge Pets

Tiny pixel pets that live on your Windows desktop. They walk along your taskbar, climb aboard
your windows, nap, and fall off when you close the window under them.

![Every built-in pet, frame by frame](docs/pets.png)

**Every pet is one small text file.** You can add your own without knowing how to code:
[make a pet](docs/MAKE_A_PET.md).

## Get it

Download `ledge-pets.exe` from the [latest release](../../releases/latest) and run it. There is
nothing to install.

Windows may say it doesn't recognise the app, because it isn't signed. If you'd rather not trust
a download, [build it yourself](#build-it-yourself).

## What you can do

| Do this | And this happens |
| --- | --- |
| Click a pet | It gets a cuddle |
| Drag a pet | You carry it; let go to drop or throw it |
| Drop it above a window | It lands on the window and rides along when you move it |
| Right-click a pet or the tray icon | Choose pets, change their size, or quit |

Pets hide while a game or video is fullscreen.

## Good to know

- It is made for Windows 10 and 11, and so far has only been tested on Windows 11.
- It never goes online.
- It is about 220 KB. In a 20-second check with one pet out, it used about 11 MB of memory and
  0.1% of one CPU core. That was one PC, so yours may differ.
- Settings and your own pets are in `%APPDATA%\Ledge Pets`. To uninstall, delete that folder and
  the exe.

## Build it yourself

Install [Rust](https://rustup.rs), then:

```
cargo run --release
```

## Help out

New pets are the easiest way to join in, and code is welcome too. See
[CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE). Pets added to this repository are shared under the same license.

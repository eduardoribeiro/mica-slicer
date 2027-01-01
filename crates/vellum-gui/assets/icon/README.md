# Vellum app icon

Original artwork made for Vellum, licensed with the project (AGPL-3.0-only): a green **V** (two
leaning strokes meeting in a drop) on a dark green rounded square.

- `vellum.svg`: the master. Everything below is rendered from it (and from the disk image and
  installer art) by `scripts/render-brand.swift` (macOS only):
  `swiftc -O scripts/render-brand.swift -o /tmp/render-brand && /tmp/render-brand all`,
  run from the repository root.
- `vellum-{16,32,64,128,256,512}.png`: the artwork as drawn, on a transparent canvas (Linux, the
  window icon, the About window, Docker, Unraid).
- `vellum.ico`: every size Windows asks for (16, 20, 24, 32, 40, 48, 64, 96, 128 px as 32-bit
  bitmaps with alpha, 256 px as PNG). `build.rs` embeds it in `vellum-gui.exe`; the NSIS
  installer and uninstaller use it too, with `packaging/windows/installer-sidebar.bmp` on their
  welcome and finish pages.
- `vellum.icns` (macOS): the same artwork with the margin macOS icons have (824 of 1024 px).
- The web dashboard's favicon is the same artwork inlined in `crates/vellum-web/src/page/index.html`.

There is one master for every size: the earlier separate small-size variant is gone, so check
the 16 and 32 px renderings by eye after changing the artwork.

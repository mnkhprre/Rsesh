# Application icons

- `AppIcon.icon`: the macOS 26 icon (Icon Composer document, editable with
  Icon Composer, in Xcode). Its layers are `Assets/owl.png` (the owl, G17,
  drawn from `jseshGlyphs/.../G17.svg`) and `Assets/gear.png`; the light and
  dark backgrounds are in `icon.json`. macOS chooses the light, dark, tinted
  or clear rendering from the system settings.
- `Assets.car`: `AppIcon.icon` compiled; copied into the application's
  resources (`bundle.macOS.files` in `tauri.conf.json`) and named by
  `CFBundleIconName` in `../Info.plist`.
- `icon.icns`, `icon.ico` and the PNG files: the flat icon, for macOS
  versions before 26, Windows and Linux.

After editing `AppIcon.icon`, rebuild `Assets.car` from `src-tauri`:

~~~bash
xcrun actool icons/AppIcon.icon --compile icons --app-icon AppIcon --platform macosx --minimum-deployment-target 10.15 --output-partial-info-plist /dev/null && rm icons/AppIcon.icns
~~~

# Windows-style themes

On Windows, **Edit → Preferences → Appearance** offers a visual theme:

| Theme | Look |
| --- | --- |
| Default (GNOME style) | libadwaita as shipped |
| Windows 11 | Fluent: soft Mica-grey window, 4 px rounded controls, accent focus line on text boxes, pill toggle |
| Windows 10 | Flat Win32 controls: grey buttons that turn blue on hover, 1 px borders, white text boxes |
| Windows 95 / 98 | 3D beveled controls on `#c0c0c0`, sunken white inputs, navy selection, segmented progress bar, always-visible scrollbars |

The page shows a dropdown and, below it, inert sample controls. The theme applies
immediately to every open window and is saved under `appearance.theme` in
`preferences.json` (`default`, `windows11`, `windows10`, `windows98`). The tab and the
saved choice are ignored on other platforms.

## How it works

GTK4 has no native Windows theme engine and libadwaita ignores the system GTK theme, so
each theme is a CSS provider added above libadwaita's own stylesheet:

* `src/windows_theme.rs` lists the themes and installs the provider
  (`apply`), pins libadwaita to its light scheme, and, for Windows 95/98, turns overlay
  scrolling off so scrollbars are permanent.
* `src/themes/windows11.css`, `windows10.css`, `windows98.css` hold the styles. They are
  original work written for Akhsia, not copies of any third-party theme.
* Each file first overrides libadwaita's named colors (`@define-color accent_bg_color`,
  `window_bg_color`, …), then restyles the shape of each widget.

## Known limits

* The main window keeps the **native Windows title bar** (the app forces `GTK_CSD=0`), so
  its title bar always looks like the host's Windows. The Preferences, Edit Report and
  other libadwaita windows draw their own title bar and get the theme's (navy gradient
  for Windows 95/98).
* The report table grid and page canvas are drawn by the app with fixed colors and do not
  follow the theme.
* All three themes are light-only for now.

## Developing a theme

Two environment variables avoid editing settings or rebuilding:

```powershell
$env:AKHSIA_THEME = "windows98"                       # force a theme at startup
$env:AKHSIA_THEME_DIR = "$PWD\src\themes"             # read <id>.css from disk at run time
```

With both set, edit a `.css` file and relaunch to see the change. Parse errors are printed
to stderr as `Theme CSS problem at …`, and a unit test
(`windows_theme::tests::bundled_stylesheets_parse_cleanly`) fails if any bundled
stylesheet has one, because GTK otherwise drops bad CSS silently.

Useful facts when styling libadwaita:

* The round window-control buttons are drawn on `windowcontrols > button > image`, not the
  button; clear that background to square them off.
* Many dialogs are separate windows; match them by title when testing.
* `.akh-main-toolbar` is the class on the main toolbar, so themes can flatten its buttons.

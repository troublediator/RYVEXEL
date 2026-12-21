# Foundation assumptions

These decisions were required to create a local scaffold. They are reversible.

- Working product name: RYVEXEL. The specification still says TBD.
- Tauri identifier: `app.ryvexel.desktop`.
- Database file name: `ryvexel.sqlite` in the Tauri local data directory.
- Interface language: Russian (`ru`) by default when no `uiLanguage` setting is stored. English (`en`) is available in Settings. The choice is persisted in the local SQLite settings table and does not follow the OS locale.
- Navigation: nine sections from the product specification.
- Package manager: npm, with `package-lock.json`.
- Default settings: load mode `balanced`, history session limit `50`, history maximum age `90` days, store block hidden.
- Telegram URL, donation links, update endpoint, signing certificate, threat database, and YARA rules are absent. Those features stay disabled.
- Installer, WebView2 delivery mode, and Windows verification are deferred.

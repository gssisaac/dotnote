# Dotnote for Windows

Tauri v2 shell around the same web app a browser opens. Dotnote is deployed per person into their own Cloudflare account, so this window does not bundle a notes server. On first launch it asks for that deployment URL, checks `/api/health`, then loads the URL. Session cookies, IndexedDB, and the editor stay on that origin, the same as a browser tab.

There is no Mac desktop build in this tree.

## What the Windows app does

- Asks for a Dotnote URL once and remembers it (`%APPDATA%\cloud.dotnote.desktop\deployment.json`).
- Closing the window hides it. The process stays in the notification area.
- Clicking the tray icon restores and focuses the window.
- A release build registers itself in the current-user Run key so it starts when Windows signs in.
- A second launch focuses the window that is already running.
- `target="_blank"` and off-origin links open in the system browser.
- File import uses the webview's own file and folder pickers.

The tray menu can open the window, change the Dotnote URL, or quit.

## Dev

From the repo root, on Windows with Rust, MSVC, and WebView2:

```bash
pnpm --dir desktop install
pnpm --dir desktop icons
pnpm --dir desktop dev
```

Debug builds skip sign-in start so `tauri dev` does not register a temporary binary.

## Release

```bash
pnpm --dir desktop install
pnpm --dir desktop icons
pnpm --dir desktop build
```

The NSIS installer is written to `desktop/src-tauri/target/release/bundle/nsis/`. Install mode is current user, matching Limenote's Windows installer.

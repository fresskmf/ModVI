# ModVI

Windows desktop preview for the original VODKA runner. This milestone is a read-only file inventory. It does not install, enable, load, update or remove mods.

## Run from source

Install Node.js with npm, Rust with the MSVC toolchain, Visual Studio C++ build tools and WebView2. From the repository root, run these commands in PowerShell.

```powershell
npm.cmd ci
npm.cmd run tauri dev
```

You can explore the sample library without installing VODKA. The repository excludes compiled executables, game files and local inventories. See the [changelog](CHANGELOG.md) for the 0.1.0 preview scope.

## Try the library

1. Explore the sample entries. They are examples, independent of your folders.
2. In Settings, optionally choose an empty library directory outside VODKA. This creates modvi.db. Reopen an existing library by selecting its folder.
3. Choose the folder containing vodka.exe. The list switches to local files. You can skip the library folder to scan without storing inventory in SQLite.
4. Click Rescan after external changes. Disconnecting clears the saved folder selection and leaves the files intact.

The scan lists DLL, ASI, Lua, Luau and .disabled files under mods and plugins, up to eight levels. It does not prove package identity, version, activation or compatibility. Local WebView preferences remember paths, favorites, sidebar state and view. The optional SQLite database holds the latest file inventory per runner folder. No live update or game integration runs in the background.

## Verification

- `npm run build` checks TypeScript and bundles the web interface.
- `cargo test --manifest-path src-tauri/Cargo.toml` exercises a temporary fixture.
- `npm run tauri build -- --debug --no-bundle` embeds the frontend in src-tauri/target/debug/modvi.exe for local use. A plain cargo build can replace that path with a development binary requiring Vite.

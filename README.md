# ModVI

Windows desktop preview for native VODKA mods. Scan installed files and add new native packages after reviewing every destination.

## Run from source

Install Node.js with npm, Rust with the MSVC toolchain, Visual Studio C++ build tools and WebView2. From the repository root, run these commands in PowerShell.

```powershell
npm.cmd ci
npm.cmd run tauri dev
```

You can explore the sample library without installing VODKA. The repository excludes compiled executables, game files and local inventories. See the [changelog](CHANGELOG.md) for the preview history.

## Try the library

1. Explore the sample entries. They are examples, independent of your folders.
2. In Settings, optionally choose an empty library directory outside VODKA. This creates modvi.db. Reopen an existing library by selecting its folder.
3. Choose the folder containing vodka.exe. The list switches to local files. You can skip the library folder to scan without storing inventory in SQLite.
4. Click Rescan after external changes. Disconnecting clears the saved folder selection and leaves the files intact.

The scan lists DLL, ASI, Lua, Luau and .disabled files under mods and plugins, up to eight levels. It does not prove package identity, version, activation or compatibility. Local WebView preferences remember paths, favorites, sidebar state and view. The optional SQLite database holds the latest file inventory per runner folder. No live update or game integration runs in the background.

## Add a native mod

Choose a library and VODKA folder, then select **Add mod**. Pick a ZIP or extracted folder containing a single mods directory, or a folder with loose DLL or ASI files. Review every file. Only use trusted packages. Close VODKA and the game and back up your saves first. Check the switches in VODKA after installation.

ModVI keeps a receipt in SQLite. It refuses existing files, including edited settings. A failed copy triggers removal of newly created files. After an interruption, review Install history and compare files manually before retrying. Empty directories may remain. Local 7Z and RAR imports require 7-Zip. Modmee setup is a separate, confirmed external process. Check dependencies and activation manually. ZIP and extracted inputs are limited to 256 MiB and 4096 entries.

## GitHub imports

Select **Add mod → Import from GitHub**. Paste a public repository URL such as https://github.com/boink821-ux/VCnetwork or a release page ending in /releases/tag/v1.4.1. Repository links use the latest stable release. Choose a published ZIP asset to download it into memory for inspection. Auto-generated source archives are excluded. GitHub rate limits apply.

The importer checks the asset length and any published SHA-256 digest. A matching checksum does not prove a mod is trustworthy. The native installer still requires your confirmation. A Modmee setup ZIP needs separate setup.

## Packages and profiles

Use Packages to adopt existing files, review disk changes and manage deployments. Disabling removes managed files from the runner while keeping copies in the library. Back up that library before moving or deleting it. GitHub release checks can contact GitHub when opening Packages. Queue ZIP assets and review staged updates before applying. Pins, prerelease settings and rollback history are per package. Limiting history does not purge cached content.

Profiles save package versions and configuration. JSON exports contain references and hashes, so keep the matching library. Link only a packaged personal build directory, refresh it after rebuilding, and restore the original to resume upstream updates. ModVI does not compile repositories.

## Runner migration and Keystone

The original VODKA layout is the baseline. Experimental detection accepts vodka-continued.exe and larp-launcher.exe. A renamed or shared vodka.exe is labeled VODKA. Only use these options with runners that support the same native mods folder. No automatic build, graphics or performance verification is performed.

Choose the destination in Settings using the same library. In Packages open **Copy from another runner**, select the source folder and copy one saved package at a time. The destination starts disabled. Review compatibility and enable explicitly. The original remains in place.

Settings can inspect game-folder mods/*/mod.json files or run [Keystone](https://github.com/dazacode/keystone) doctor after confirmation with its own configuration. These tools do not enable Keystone loading in a native launch. Use your existing launcher as usual.

## Verification

- `npm run build` checks TypeScript and bundles the web interface.
- `cargo test --manifest-path src-tauri/Cargo.toml` exercises a temporary fixture.
- `npm run tauri build -- --debug --no-bundle` embeds the frontend in src-tauri/target/debug/modvi.exe for local use. A plain cargo build can replace that path with a development binary requiring Vite.

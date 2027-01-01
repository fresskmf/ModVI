# ModVI

[How ModVI works](CONTEXT.md) · [Windows user guide](GUIDE.md) · Also available offline in Help.

ModVI manages GTA VI mods, profiles and personal builds on Windows. Review and apply packages in ModVI, then close it and play through your preferred launcher.

## Windows preview · 0.9.37

Import a personal ZIP or packaged folder from the mod’s Personal builds tab. [Switch original and personal builds independently per runner](GUIDE.md#switch-builds-without-uninstalling). [Register and switch runners](GUIDE.md#register-and-switch-runners). [Transfer saved mods](GUIDE.md#install-an-existing-mod-on-another-runner) to supported runners including portable Tequila. [Tequila direct imports and direct VISE setup](GUIDE.md#filter-the-library-and-add-mods-to-tequila) are available for portable installations. Custom runners remain inventory only. Original VODKA retains managed deployment.

Use either the per-user setup executable or the standalone x64 application. Close existing ModVI windows first. Back up your library folder, including modvi.db and packages, before changing versions.

- **Setup** installs ModVI for the current Windows user, registers it under Installed Apps and offers a desktop shortcut. Use the default application folder. Keep your mod library, runner and game outside it.
- **Standalone** runs without installation. It still uses Windows app data and your external library. Running it does not make settings portable.
- **Upgrades** retain the app identifier. Run the newer setup under the same Windows account. Check the existing paths in Settings before changing any mods. If necessary, select your existing library folder, then your runner.
- **Removal** uses Windows Settings → Apps → Installed apps → ModVI. Leave data removal unchecked to preserve local preferences. Uninstalling the manager does not remove deployed mods or undo third-party setup.

Preview artifacts are unsigned. SHA256SUMS.txt lets you compare downloads against a separately trusted copy of the hashes. Publication is manual.

## Try one mod with original VODKA

1. Close the game, VODKA and ModVI. Back up saves, the runner’s mods and plugins, and the entire ModVI library. A profile alone cannot restore everything.
2. Open ModVI and confirm the runner and library in Settings. Review Changes before applying anything. Enable one trusted native mod, then close ModVI.
3. Open VODKA as usual. Confirm the switch is enabled, then play. Close the game and launcher before switching the mod off in ModVI and checking the baseline again.

## Mod and framework checks

Opening the managed library checks GitHub metadata for unpinned GitHub mods. Successful results are cached for an hour, with daily checks while the package view stays open. In Updates, **Check mods and VISE** refreshes both. Stable uses the author’s latest stable release. Include prereleases compares the first page of GitHub releases. Version ordering supports v prefixes, major.minor and semantic versions. Unfamiliar tags need manual comparison.

Use [Update now or Review first](GUIDE.md#update-a-mod-or-framework). The optional queue groups downloads. Open the sidebar version for ModVI checks and the VISE card for framework release notes. Batch apply skips personal builds, pins, changed files, incompatible ratings and releases without a current matching newer tag and asset name. A matching tag does not prove gameplay compatibility.

VISE has separate actions. Compare with latest downloads a bundle after approval to compare core files. Missing files, a disabled proxy or an unknown version need review. The detected ASI list is a hint. Check each plugin’s requirements.

## Collections

Paste a public GitHub repository containing a root `manifest.json` with schema `gta6-mod-pack.v1` into Add mod. Each selected component is tracked separately at its reviewed revision. The picker checks declared VISE and PromptHub prerequisites, validates runtime destinations, and verifies downloaded size and SHA-256. Matching hashes do not establish publisher trust. Review [component selection and updates](GUIDE.md#pick-components-from-a-collection) before deployment.

## File ownership and cleanup

Inventory checks VISE manifest paths and hashes and previously verified publisher payloads. Changed files keep their association with a warning. Clean start removes managed mods only. If an installation record overlaps a managed removal, resolve the conflict first. Unknown files stay in place.

To remove VISE separately, close the game and launcher, back up the runner, then open Frameworks and choose Review VISE removal. This requires verified core files and the matching current publisher bundle. Review possible dependencies before confirming the official uninstaller. This action is outside ModVI undo.

## Dependencies and VISE

See [ASI plugins with settings](GUIDE.md#asi-plugins-with-settings) for paired imports and destination overrides. See [import and loader choices](GUIDE.md#import-and-choose-a-loader) for standalone ASIs, loose files and moving an existing mod. Local and GitHub packages share a deployment planner. Review [mixed packages, local updates and optional modvi.toml mappings](GUIDE.md#mixed-packages-and-local-updates). Bundled README and installation instructions provide dependency hints offline. The Dependencies tab and install previews also read the README and release notes from the package’s exact GitHub tag when available. English text matching looks for VISE, ViceHook and native mod loading. It displays excerpts and additional requirements for review. It does not infer that an absent mention means a dependency is unnecessary. GitHub failures, ambiguous phrasing, untagged sources and custom loaders may require manual review. Documentation is treated as text and cannot launch an installer.

In Frameworks, Recheck scans the selected runner. Installed VISE versions come from vise-bundle.json and core hashes from the local installation manifest. Compare with latest checks against the publisher bundle. When a version is present or local files conflict, duplicate setup is blocked. A failed attempt with no installed files can be retried. Close the game and launcher before setup. The installer uses the publisher’s noninteractive mode without the optional trainer. Check output and exit status before retrying. A verified install does not prove gameplay compatibility.

Review duplicate installers compares each retained setup tree with the official ZIP and asks before removing redundant copies. It preserves a matching installation source when available. It does not uninstall VISE. Installer ZIPs, logs and receipts are stored in the app data installers folder.

## Library snapshots and clean start

In Settings, select Create backup and choose a parent folder outside the library and runner. Verify checks the file inventory, SHA-256 values and SQLite integrity. Use Restore a copy to create a fresh library, switch explicitly, then review Changes. Only restore trusted copies. A snapshot contains SQLite and archived packages. Back up game saves, external outputs and live settings separately. App preferences and custom artwork live in WebView storage.

Changes → Clean start previews tracked files, including settings. Each mod also has Remove with settings. Normal uninstall keeps settings. Removal with settings clears one-click undo but retains archives and saved profiles. Estimate cleanup separately for unreferenced SQLite data. Review untracked files individually. Never assume every untracked file is safe to delete.

## Installation methods

Preview every destination before installing. A single plugins folder containing an ASI suggests a plugin payload. Setup or Install executables are offered separately. Publisher setup is advisable for migrations or special steps. Only choose managed deployment when direct copying is documented. A successful file check cannot confirm compatibility. For a manual upgrade, check release notes for obsolete files and required migrations.

An archive can include a root-level `modvi-recipe.json`. Example for a fictional mod:

```json
{
  "payload": "payload/editor/plugins",
  "destination": "plugins",
  "requires_vise": true,
  "installer": "Install Example.exe"
}
```

Only mods and plugins are accepted destinations. The optional version field must match the GitHub tag exactly. Omit it for local packages. Recipes cannot execute scripts, request deletions or choose arbitrary destinations. The method suggestion and remembered choice never grant permission to install.

### Publisher setups

On the method screen, a single setup is recommended by default if detected. Review the actual package and instructions. A filename alone cannot establish authenticity. For packages with a supported payload, switch to Managed to review exact file destinations. Your last choice for that source is remembered.

- **Run setup** requires a second system prompt. It extracts a fresh copy, archives the original package and saves previous files at known mapped destinations under `packages/assisted-…` in the library. No backup of unknown external changes is possible. Avoid overlapping a managed package with an external setup.
- **Open extracted folder** stages the same files and opens Explorer. Launch the installer yourself if trusted. Retain its folder for publisher recovery.
- **Library → Publisher setups** shows the source, extracted installer path, pre-install copies and status. Verify files after the wizard finishes. An installer exit alone never proves installation. ModVI compares known payload hashes excluding settings. If there is no mapped payload, or the same files were already present, confirm manually after checking the installer log. Forget record only removes tracking.
- **Updates** checks stable GitHub metadata for the latest verified or manually confirmed setup per repository. Choose Review release, find the release and choose a ZIP to repeat assisted setup. Local packages have no inferred remote. Verify older versions again if you restore them.

External setup is outside managed profiles, toggles, clean start and rollback. Use the publisher's supported removal or migration process. Restoring a library snapshot restores the record and saved files, not the live external installation or the separate installer working directory.

## App updates

Open Updates to check ModVI independently of mod releases. Automatic checks fetch metadata on startup and daily while open. Turn them off there or dismiss an individual version’s notification. A failed check leaves the last successful timestamp intact. With no published latest.json, the feed is unavailable.

A build with a trusted public key can download a newer stable installer after approval. ModVI verifies its version and signature and asks again before closing for setup. Cancel to discard it. Standalone users should download the standalone executable separately to continue running without setup. For 0.9.16.1 and earlier, install [the first trusted setup](https://github.com/fresskmf/ModVI/releases/download/v0.9.17/ModVI-0.9.17-x64-Setup.exe) manually once. The public verification key ships in 0.9.17 and later.

## Maintainer release checklist

1. Keep the encrypted Tauri key outside the repository. Back up the key and its passphrase separately. Windows DPAPI protection depends on the signing profile. Never upload signing credentials to GitHub.
2. Review the version, lockfiles and first changelog entry. Push the reviewed commit to main. From a clean checkout on the signing PC run `npm ci` then `pwsh -NoProfile -File scripts/draft-windows.ps1`. Git Credential Manager authenticates the draft upload. The script builds locally, signs both binaries, checks signatures and compares all six uploaded digests. The optional Actions workflow only checks source.
3. Review the draft, test setup and rollback, then approve publication manually as the latest stable release. Verify anonymous access to https://github.com/fresskmf/ModVI/releases/latest/download/latest.json and its setup URL. Never replace a published version. Updater signatures are separate from Windows Authenticode.

## Build Windows artifacts

After completing the prerequisites below, run `npm.cmd ci` and `npm.cmd run package:windows` with the x64 MSVC Rust toolchain. Tauri may download NSIS tooling on the first build. Find both executables and checksums in `preview/windows/<version>/`. The local 0.9.16.1 hotfix uses 0.9.16+1 in Cargo, npm and Tauri. Build metadata does not increase SemVer precedence. Install this preview manually and use a new three-part version for the next published update. This command does not install or publish the application.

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
3. Choose the folder containing vodka.exe. Library shows managed mods. Use Inventory to inspect local files. You can skip the library folder to scan without storing inventory in SQLite.
4. Click Rescan after external changes. Disconnecting clears the saved folder selection and leaves the files intact.

The scan lists DLL, ASI, Lua, Luau and .disabled files under mods and plugins, up to eight levels. It does not prove package identity, version, activation or compatibility. Local WebView preferences remember paths, favorites, sidebar state and view. The optional SQLite database holds the latest file inventory per runner folder. No live update or game integration runs in the background.

## Add a native mod

Choose a library and VODKA folder, then select **Add mod**. Pick a ZIP or extracted folder containing a single mods directory, or a folder with loose DLL or ASI files. Review every file. Only use trusted packages. Close VODKA and the game and back up your saves first. Check the switches in VODKA after installation.

ModVI keeps a receipt in SQLite. It refuses existing binaries and previews existing settings side by side with bundled defaults. It preserves your settings and checks again before copying. A failed copy triggers removal of newly created files. After an interruption, open Changes and review the proposed recovery. Modified files and pre-existing settings are left alone. Empty directories may remain. Local 7Z and RAR imports require 7-Zip. Check dependencies and activation manually. ZIP and extracted inputs are limited to 256 MiB and 4096 entries.

## GitHub imports

Select **Add mod → Import from GitHub**. Paste a public repository URL such as https://github.com/boink821-ux/VCnetwork or a release page ending in /releases/tag/v1.4.1. Repository links use the latest stable release. Choose a published ZIP asset to download it into memory for inspection. Auto-generated source archives are excluded. GitHub rate limits apply.

The importer checks the asset length and any published SHA-256 digest. A matching checksum does not prove a mod is trustworthy. The native installer still requires your confirmation.

## Package storage in 0.9.9

Back up the entire library folder before upgrading. Open older builds against a separate backup only. New native imports retain extracted originals under `packages/mod-…/v-…/original` alongside a `manifest.json` mapping each source file to its destination or library-only status. This is separate from the SQLite content used for rollback. Library cleanup leaves these package folders intact, including staged downloads.

1. Inspect an archive, directory or GitHub release. Review the source path, classification and destination of each file. Familiar documentation, license text and source files default to library-only. Keep any notices that must accompany deployed files. Unknown files marked Review stay selected for compatibility.
2. Choose **Customize layout** to adjust the source directory, optional subfolder under mods or individual files. Rebuild the preview. Only use a subfolder if the loader supports it. Required filenames and relative paths matter. Existing folder rules can help when a local import has an ambiguous root.
3. Approve the plan to copy files. Only identical managed media assets such as PNG, DDS or WAV files at the same exact path can share ownership. Removing one owner preserves the file while another deployment needs it. Shared code and settings remain exclusive. An existing unowned settings file is previewed and preserved.
4. For a pre-0.9.9 package, open **Library → mod → Files → Preview migration**. This uses current tracked content, not a reconstruction of the downloaded ZIP. Resolve external edits first. Confirm the plan to create the library copy and remove the selected files from the runner. Use Versions to restore the prior layout. Older snapshots retain their prior layouts and may conflict with later installs.
5. Open **Inventory → By mod** to see managed and library-only files together. Physical shows scanned plugins and tracked companions. Use **Original package** to browse retained files. Overview, Release notes and Licenses show recognized bundled text documents.

VISE and external installers retain their own layouts. Their external file operations are outside the native package manifest. No virtual filesystem, hard links or background process are required.

## ModVI 0.9.9 workflows

Back up your library before upgrading. Older app versions cannot preserve all 0.9.5 metadata. Close the game and launcher before applying changes. Use the original launcher for gameplay.

- **Library** groups managed files by package. Inventory lists scanned plugins and tracked companion files. Search by file or mod and use the folder icon to open the containing directory in File Explorer. Detected associations use known plugin paths. Untracked means no owner was identified. Larger controls are on the mod page. Select Changes to track existing files. Favorites, My Forks and Disabled are Library filters.
- **Native switches** use VODKA’s [disabled filename convention](https://git.gtahub.st/github/git.vodka.build--skuza--vodka/src/branch/main/launcher/src-tauri/src/mods.rs) for top-level DLL and ASI files. ModVI verifies and writes the target names through its recovery journal and keeps companion files. It leaves the launcher’s saved profile JSON alone. Other layouts use removal and restoration from the library. A deployed plugin still needs native loading enabled.
- **Updates** checks GitHub releases when the management views load. Review the asset, tag and staged files before applying. A different tag may be older. Pins, prereleases and rollback history are per package.
- **Changes** lets you adopt or revert changes and recover interrupted installs. Cleanup requires approval. The default limit is three versions including the current one. Protected files stay available. Space is returned for reuse inside SQLite and the database file may stay the same size.
- **Profiles** keeps versions, settings and enablement. Vanilla disables managed mods only. Review the list of detected external files. Exported JSON identifies a retained snapshot in this library for this runner. Keep the database. Old JSON lists still require matching installed records.
- **Personal builds** on a mod page links a packaged output directory. Use your own tools to build, then refresh the preview. Each personal build has a content ID. Switch builds with independent settings and return to the original to apply upstream updates. Use the mod’s Settings tab to edit tracked UTF-8 settings up to 512 KiB. One previous edit is available for undo.
- **Frameworks** shows VISE core files, detected ASI plugins, ViceHook compatibility and experimental Keystone tools. Install VISE or update it using the publisher’s checksum-verified Windows bundle after confirmation. Close the game and launcher first. External installers may replace the runner’s proxy and are outside ModVI rollback. Verify latest files to identify an existing matching version. A file match cannot prove in-game loading.
- **Add mod** accepts GitHub repositories, tag pages, public GitHub release ZIP URLs, local archives and directories. Review the detected method and keep extracted setup files for publisher undo.

## Runner migration and Keystone

The original VODKA layout is the baseline. Experimental detection accepts vodka-continued.exe and larp-launcher.exe. A renamed or shared vodka.exe is labeled VODKA. Only use these options with runners that support the same native mods folder. No automatic build, graphics or performance verification is performed.

Choose the destination in Settings using the same library. In Profiles open **Copy from another runner**, select the source folder and copy one saved package at a time. The destination starts disabled. Review compatibility and enable explicitly. The original remains in place.

Frameworks can inspect game-folder mods/*/mod.json files or run [Keystone](https://github.com/dazacode/keystone) doctor after confirmation with its own configuration. These tools do not enable Keystone loading in a native launch. Use your existing launcher as usual.

## Interface checks

Run `node --test scripts/asi.test.mjs scripts/notices.test.mjs scripts/collection.test.mjs` with Node 24. To test the built interface, run `npm run build`, make playwright-core available to Node and run `node scripts/ui-smoke.cjs` on Windows with Edge installed. The smoke test replaces desktop calls with sample data and intercepts network requests. It does not exercise live runners or installers.

## Verification

- `npm run build` checks TypeScript and bundles the web interface.
- `cargo test --manifest-path src-tauri/Cargo.toml` exercises a temporary fixture.
- `npm run tauri build -- --debug --no-bundle` embeds the frontend in src-tauri/target/debug/modvi.exe for local use. A plain cargo build can replace that path with a development binary requiring Vite.

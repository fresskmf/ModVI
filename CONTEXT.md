# How ModVI works

Reviewed against the ModVI 0.9.37 preview source. Check the release history for later changes.

## Why the app exists

ModVI is a Windows desktop mod manager for GTA VI. It gives you a way to try a mod, keep a working version, change its settings and get back to a known setup while continuing to play through the original VODKA launcher.

Close the game and launcher before changing files. Open ModVI, review and apply changes, then close ModVI. Open VODKA as usual, check the active profile and loader switches, and press Play. ModVI has already placed the files where the runner can find them. No ModVI service or overlay needs to run during play.

This preserves the familiar launch path and leaves translation, graphics settings and shader caching to the runner. Mods, frameworks and runner changes can still affect performance. Frame-rate and shader parity require gameplay measurements.

## Follow one ZIP from Downloads to the game

1. **Inspect.** Drop one file or folder, choose it in Add mod, or paste a supported GitHub link. A local ZIP is read into memory for review. Cancelling that preview leaves the source and runner alone. A GitHub inspection can download an asset. Multiple assets and selectable collections still need a choice.
2. **Plan.** Read the proposed destinations and dependency evidence. A package can contain a script, a plugin, configuration and documentation. Each file gets its own destination or a library-only label. The author’s required folder structure matters.
3. **Approve.** Check the source and back up saves. For a managed install, ModVI retains the package contents in the selected library, checks the live destinations, writes the approved files and verifies their contents. A collision or changed file can stop the operation. Review Changes after an interruption.
4. **Play.** A verified file means the bytes matched the installation plan. Only the loader and a gameplay check can establish that the mod loaded and behaves correctly.

For example, a package with `Camera.luau`, `CameraInput.asi` and `README.md` can be one Library entry. Its script goes to `scripts/`, its helper to `plugins/` and its README stays in the library. Disable or remove the package as a unit. Keeping documentation separate also lets many packages contain the same README filename.

### What can I delete?

| Location | What it holds | What to keep |
|---|---|---|
| Downloads | The ZIP or folder you supplied | After a verified managed install, ModVI no longer needs that source. Keep the ZIP separately if you want the exact archive, signature or a redistributable copy. |
| Selected library, `packages/…/original/` | Extracted files for an archived package version | Keep the package tree with its adjacent `manifest.json`. ModVI does not preserve the original ZIP byte for byte. |
| Selected library, `modvi.db` | Managed records, content, profiles, version history and recovery state | Back up the database and package tree together. A profile JSON alone cannot rebuild the library. |
| Runner, `mods/`, `plugins/`, `scripts/` | Files the launcher and loaders can use | Manage these through ModVI. Inspect external edits and unknown owners before changing anything. |
| Publisher setup and development folders | Installer backups, undo tools, project source or build outputs | Keep these separately. A managed package archive cannot replace your source repository or a publisher’s recovery tools. |

Use **Settings → Backup and recovery** to create and verify a library snapshot. Restore to a new folder, select it and compare the runner in Changes. Restoring a library does not rewind the game folder. Back up saves, live edits, runner files, external installs, preferences and artwork separately.

## How ModVI decides where files belong

- Within the selected source directory, an optional `modvi.toml` declares exact mappings, dependencies and version. A package recipe can describe a layout when there is no manifest. Otherwise ModVI considers supported folder structures, file types and specific bundled instructions. It cannot interpret every installer or README.
- Bundled instructions work offline. A tagged GitHub source also supplies README and release-note evidence. Remote text cannot launch an installer. **Required** describes what the mod needs. **Verified** describes checks on this runner. **Unknown** means evidence is incomplete.
- For one loose ASI with matching settings, the review screen keeps the files together. Explicit layouts take priority. Tagged and bundled file instructions or required loaders can select a preview root. Check the evidence, VISE version guidance and all destinations. Ambiguous choices require manual selection. Overrides reset approval. Moving an installed ASI with companions is outside this workflow.
- For a standalone ASI, choose the loader supported by the author. When both are valid and VISE is verified with its proxy enabled, ModVI suggests `plugins/`. The ViceHook or native alternative uses `mods/`. VISE can include ViceHook.dll, so seeing the DLL alone cannot establish which loader is active. Use one copy. An eligible managed ASI can be moved from Overview after confirmation.
- VISE is a shared framework. Check it in Frameworks or use Manage VISE during import and return to the preview. A script can also need `vise-luau.asi` and the corresponding profile switches. A publisher installer may modify files outside the managed plan. Keep its undo material.
- Package paths may contain up to 32 components and 1,024 UTF-8 bytes. Runner paths retain the seven-component and 220-byte limits. A recognized installer runtime and setup without explicit package rules go through publisher setup. The runtime stays out of automatic game file mapping.
- A supported collection lets you choose components individually. A mixed package can instead use several folders for one mod. Splitting or combining them arbitrarily would break ownership and rollback.

## Where to look when something changes

| Question | Start here |
|---|---|
| Which mod owns this file? | Inventory shows scanned paths and known owners. Use the folder icon to inspect the location. Untracked means ownership is unresolved. |
| What did I install? | Library groups files by package. Open a mod for dependencies, versions, settings, files and release notes. |
| Can I try a newer version? | Updates checks eligible GitHub releases. Update now handles a single checksummed ZIP after confirmation. Review first stages it for comparison. The optional queue groups downloads. For local builds, import the new package and confirm a matching update. Pin a known working version or roll back from retained history. |
| Can I maintain a mod myself? | Import the packaged ZIP or folder on Personal builds. Link folder also remembers the development output path for refresh. Switch between official and personal builds. ModVI does not merge upstream code or compile a fork. |
| Did the launcher or another tool change something? | Rescan in Changes. Compare the edit before adopting or restoring it. Review recovery records before retrying a failed operation. |
| How do I return to a baseline? | Profiles capture managed versions, settings and enabled states. Vanilla disables managed mods. External plugins and frameworks may remain active. |

On original VODKA, eligible top-level native binaries use the launcher’s disabled filename convention. Other layouts can be removed from the runner and restored from retained content. Normal removal keeps settings. **Remove with settings** and **Clean start** have broader effects. Review their lists carefully. Cleanup of retained versions is a separate, approved action.

## Design decisions to preserve

- All runners compares managed snapshots from the selected library. shared.rs rechecks transfers before committing through the existing recovery journal. Portable Tequila allows reviewed transfers, direct single-package imports and removal of unchanged ModVI copies. Open a shared row directly for the tabbed mod page. Runners compares installations and controls transfers. The active managed runner keeps editing controls. Personal builds uses builds.rs on supported installations including portable Tequila. Library.linked holds clean package snapshots shared by original group. Since 0.9.37, vault.rs saves the extracted personal package beside the original releases in a personal subfolder. Imports are local and independent of the input path. Only linked folders retain a refresh path. Cleanup traces stored content hashes in managed state. Existing personal snapshots stay in place. Each installation retains its own original, active build and settings. A reviewed switch goes through the deployment journal. Existing matching plugin INIs can be saved separately without adopting them for uninstall. Other detail edits remain limited to the active managed runner. Filters do not change the active import destination. Frameworks can install or update VISE in the verified portable Tequila root using the publisher’s explicit directory option. The native subfolder is detection only. A runner does not identify the game launcher. Keep ModVI independent of game launchers and obtain consent before adding any unavoidable launcher dependency. Detection of external files is advisory. Registration alone never grants general write support.
- Runner registrations live in modvi.runners.v1. The shared library retains runner records by canonical installation path. Recognized names, locations and management modes live in src-tauri/src/runners.rs. Registration does not authorize a new write adapter. Use Inventory only until a new runner’s package ownership, framework behavior and activation are understood. README hints never grant write access.
- Keep the original VODKA workflow usable without ModVI running. Keystone tools and other runner migrations remain experimental. Check each runner independently.
- Automate inspection and update discovery. Keep deployment, app updates, publisher setup and destructive cleanup under user control. Select the sidebar version to check ModVI itself. VISE uses the publisher’s installer and has its own release notes and confirmation.
- Prefer package metadata and reusable rules over mod-specific branches. Preserve user edits and show conflicts. Never infer that an unknown file is disposable.
- Keep release signing local. A draft is for review. The public updater uses a published release and verifies its signature.

## Maintaining this context

The desktop UI uses React and TypeScript. Tauri 2 connects it to Rust and SQLite. Start with the following files when checking a behavior.

| Concern | Source |
|---|---|
| Import review and dependency evidence | `src/AddMod.tsx`, `src/Dependencies.tsx`, `src-tauri/src/dependencies.rs` |
| Inspection, routing and package archive | `src-tauri/src/install.rs`, `analysis.rs`, `routes.rs`, `vault.rs` |
| Ownership, versions, profiles and recovery | `src-tauri/src/ownership.rs`, `manage.rs`, `snapshot.rs` |
| GitHub, collections, assisted setup and VISE | `src-tauri/src/github.rs`, `collections.rs`, `assisted.rs`, `vise.rs` |
| App updates and release packaging | `src-tauri/src/app_update.rs`, `scripts/draft-windows.ps1`, `scripts/sign-windows.ps1` |

For a behavior change, update this overview and the applicable steps in `GUIDE.md`, which supplies the app’s offline Help. Record the release delta in `CHANGELOG.md`. Distinguish temporary-runner tests, simulated UI checks and live gameplay. Before calling a build 1.0-ready, record real mod installation, recovery, launcher play, upgrade and performance outcomes.

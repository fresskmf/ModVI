# ModVI for Windows

## Install or migrate from a preview

Close VODKA and the game. If you already use ModVI, create and verify a library backup in Settings. Save game saves, live configuration files and installer backups separately. Close the old app and run the x64 Setup executable under the same Windows account. Keep your existing library. There is no need to uninstall first.

Builds through 0.9.16.1 require a manual upgrade to a trusted release. The standalone executable shares preferences and library data. To stay standalone, download its replacement separately.

## Filter the Library and add mods to Tequila

Starting in 0.9.33, Library shows **All runners** and an **only** filter for each registered installation. These filters change the list. The top-left runner selector sets the destination for **Add mod**, pasted links and dropped files. Check the destination path before approving.

Select portable Tequila, then use **Add mod** to inspect a single local package, folder, loose file or GitHub release. Native packages can install without VISE. Use **All runners** to copy a saved version instead. **Tequila only** shows ModVI-managed packages on Tequila. Use Inventory to inspect external files.

Open **Frameworks** to check Classic and Native VISE core files, ViceHook and the Luau plugin. For portable Tequila, close the game, back up the runner, then choose **Install VISE** in ModVI. Confirm the version and directory containing tequila.exe. ModVI verifies the official bundle and runs its installer without the trainer. No game launcher is required. It targets the runner root only. The separate native folder is detection only. Select **Recheck** to refresh release notes and check for updates. Review disabled proxies, marketplace conflicts or unverified existing files before retrying. If checking from an import preview, return to the import to rebuild its checks. File detection does not prove that a plugin is loaded.

Tequila direct imports use the same ownership checks and recovery journal as transfers. Existing files, publisher setups and direct collection installation are unsupported. **Remove copy** removes only an unchanged ModVI installation and its tracked settings after approval. Check activation separately.

## Install an existing mod on another runner

Open a shared Library row to see Overview, Dependencies, Release notes, Files, Settings, Versions, Personal builds, Licenses and Runners. Back to Library or Escape restores your search. Editing is available for the active fully managed runner. Supported installations including portable Tequila also allow reviewed build switches.

With multiple registered installations, Library opens on **All runners**. Select any registered runner to filter managed installations. Switching to Tequila keeps the shared library accessible. A mod can have different saved versions and settings on each runner.

1. Select a mod to open its tabbed page. Choose **Runners** to compare destinations. Choose a source under **Selected installation**. The list groups managed records by collection component, GitHub repository or local package name and runtime filenames. Similar names on disk alone cannot establish ownership.
2. Select **Install on** beside a runner. Review the destination, version and files. The transfer uses verified library content, including tracked settings. It does not fetch another ZIP, clone profiles, transfer version history or install frameworks.
3. Close the game and launchers, back up settings, and approve this destination. Repeat for another installation if desired. **Installed** means the saved file hashes match. Verify activation and compatibility separately in the destination launcher.

Copies on managed runners can be managed independently. For portable Tequila, use **Remove copy** to review removal of unchanged ModVI transfers and their tracked settings. Activation and other externally installed packages remain outside ModVI’s transfer controls. The transfer never writes the marketplace manifest. A matching external file, missing loader, unsupported layout, unresolved settings change or protected path can block a transfer. Resolve the warning before retrying. Use Recover after an interrupted change.

## Switch builds without uninstalling

Open the mod in **Library**. Under **Runners**, choose **Selected installation** to pick the copy you want to change. Check the folder shown on **Personal builds**. The active import runner stays the same.

1. Drop one packaged ZIP or folder on **Personal builds**, or choose **Import ZIP** or **Import folder**. Include the original runtime layout, for example `plugins/Example.asi`. Enter an optional build name and version, then choose **Save to library**. An import is a local copy. You can move the input afterward. To keep a development output path for **Refresh build**, use **Link folder** instead. Select compiled output and leave your source checkout separate.
2. Close the game and runner. Back up settings. Choose **Review switch** next to a saved build, check the destination and file list, then **Apply switch**. One build runs per installation. Other runners stay unchanged.
3. Choose **Original** and review the switch to return to the saved release. Restore it before applying upstream updates. Transferring an active personal build to a new runner also retains its original for switching back.

**Open builds folder** shows the saved snapshots in Explorer. For an organized mod, new builds live under `packages/<mod>/personal/build-<version-or-name>-<fingerprint>/` beside the original release folders. Each contains a manifest and the unpacked files under `original/`. The ZIP container itself is not retained. Adopted mods without an original package get a separate local package directory. Older snapshots remain in place. Import the packaged output again to save a copy in the new layout.

The label and package contents identify a revision. Importing identical files with identical labels reuses the snapshot. Changing a label or file creates another revision. Library cleanup protects saved builds. Keep the database and package folders together. A matching plugin or script path is required and does not prove compatibility.

ModVI saves edits to tracked settings when switching. The INI option keeps separate snapshots of an existing same-name INI beside an ASI or DLL with the same path in both builds. The first switch keeps the current values. Later switches can restore that build’s previous values. Uncheck it to leave generated INIs alone. Other generated files stay outside this feature. Enable disabled copies and resolve pins, staged updates and conflicts before switching. Earlier linked builds may need **Link folder** once to share them across runners.

## Register and switch runners

In 0.9.31, click the runner name at the top left or open Settings → Runners → Manage runners. An existing connected runner is remembered automatically. Select **Add runner** on a discovered installation to register and switch. For a portable installation, choose its folder or drop the folder or executable into the runner dialog. Nothing launches or deploys when you switch.

- **Managed** — Original VODKA. Continue using its normal launcher.
- **Experimental** — Existing VODKA Continued and LARP integrations. Verify compatibility before making changes.
- **Direct imports** — Portable Tequila accepts eligible single packages and saved mods from All runners. Verify the runner folder and use Frameworks to install VISE before transferring dependent plugins or scripts.
- **Inventory only** — Unknown executables and ambiguous installations. Inspect supported files under mods, plugins and scripts.

Scan again checks known AppData locations, Windows App Paths and matching uninstall records. A folder with linked deployment roots is refused. Open Detection details to name installations or check an optional public GitHub README. Folder and loader mentions are hints. They never authorize changes.

Each registered folder has its own selection and runner-specific records in the shared library. Keep using the same library folder. Switching does not copy profiles, mods or settings. Forget shortcut removes an inactive bookmark only. If a drive is offline, reconnect it at its original path. A relocated folder gets separate history.

At startup and on rescan, ModVI compares executable size and modification time and rechecks the detected runner type. A change in identity or support requires review. These checks do not prove version compatibility or executable authenticity.

## Connect a runner and library

Open Settings → General → Open setup guide. Select detected VODKA or browse to the folder containing vodka.exe. Choose an empty folder outside the game and runner, or reopen the folder containing modvi.db. Disconnecting a folder leaves its files in place.

Review existing files in Inventory. Use Changes → Track existing files only for files you know belong together. Open Frameworks to inspect VISE. Skip it when the mod author says it is unnecessary.

## Install a mod and review its files

Choose Add mod. Paste a GitHub repository or release link, choose an archive or select an extracted folder. 7Z and RAR require 7-Zip. Review the release, dependency evidence, selected payload and every destination before approval. Unknown compatibility needs your judgment.

Managed deployment copies runtime files to their expected locations. Documentation can stay in the package library. If the layout is ambiguous, select the payload folder using a personal layout recipe. Stop if a destination conflicts with another mod.

For packages that offer publisher setup, follow the author’s migration instructions. Check the installer destination and retain its folder for undo. Verify the result in Library. Only choose managed copying when the author supports it. External setup can write outside ModVI’s recovery coverage.

## What happens to a ZIP in Downloads?

A local ZIP stays in Downloads. Dropping it opens a preview in memory. After you approve a managed install, ModVI keeps the extracted package files and a manifest in your library and deploys the selected files to the runner. Once installation is verified, you can delete the downloaded ZIP unless you need the original archive itself. Keep publisher setup folders and undo tools separately.

Back up modvi.db and packages together using Settings. A profile export depends on that library. For a missing or unfamiliar file, check Inventory for its owner and review Changes before deleting anything.

## Import and choose a loader

Drop one archive, folder, ASI, DLL, Lua or Luau file onto the configured app. You can also paste a public GitHub repository, tagged release or release ZIP link in the main window or Add mod. Paste outside other text fields. A single supported release ZIP opens for review automatically. Choose between multiple assets or select individual collection components. Inspection may download the package but installation always awaits approval.

Use Manage VISE → Back to import to check the framework without losing your preview. For a standalone ASI, review Dependencies and select one destination. An author may support ViceHook in mods or VISE in plugins. When documentation clearly supports both, a verified VISE setup with its proxy enabled is preferred. A DLL on disk cannot prove that ViceHook is active. If instructions conflict or are missing, confirm the loader with the author. Check that the destination matches before approving. Changing the loader rebuilds the preview and clears approval.

To switch an installed standalone ASI, close the game and launcher. In Library, open its Overview, check Dependencies, then confirm Move to plugins or Move to mods. The file must be managed, enabled, unmodified and free of staged updates. The new path must be free. The choice carries forward to compatible staged GitHub updates. Saved profiles and prior versions retain their own layouts. Packages with fixed manifests, installers, collections or companion files require their package-specific layout. A successful file check does not confirm in-game behavior.

## ASI plugins with settings

Starting in 0.9.30, a loose ASI and matching sibling settings such as Example.asi and Example.ini share one destination. This works for local imports with bundled instructions and GitHub releases with tagged documentation. A manifest, recipe or explicit runner folder takes priority. Packages containing other deployed files, multiple plugins or publisher setup are outside this chooser.

1. In Review installation, expand **Destination instructions** under Dependencies. ModVI looks for English directions naming the ASI and a supported folder, then considers a required loader. A clear match preselects a preview. Ambiguous or missing guidance requires your choice. Either-loader guidance can suggest a preferred option while leaving the decision to you.
2. Choose **VISE** for plugins/ or **ViceHook / native** for mods/. Confirm both paths under Deployment plan. If your loader explicitly supports a subfolder, use **Customize layout** and rebuild the preview. A subfolder stays inside the selected root. Changing the plan resets approval.
3. Check any VISE minimum and recommended versions against the verified installation. Version hints recognize explicit forms such as “v1.2.0+ recommended” and “v1.1.0+ minimum”. They cannot confirm runtime compatibility. Back up saves and close the game and launcher before installing.

For NativeQuit v0.5.1, expect plugins/NativeQuit.asi and plugins/NativeQuit.ini with LICENSE in the library. The author recommends VISE 1.2.0 or newer and lists 1.1.0 as the minimum. Existing installations are never silently relocated. The Overview move command remains limited to one standalone ASI.

## Packages with a bundled installer

Select the Windows asset for VODKA. A Linux-only shared library (.so) cannot be loaded by the Windows runner. For a package containing a publisher setup and its own runtime, ModVI can offer publisher setup only. Copying a loose plugin from such a package can leave out assets generated by the installer.

Review the publisher and close the launcher and game. Back up the runner and saves separately. Open extracted folder prepares a copy for inspection. Run setup requires separate confirmation. The publisher controls the final destination and may change files beyond ModVI’s recovery records. Check the installer log and keep its undo files. Avoid installing a second copy manually.

Package paths allow up to 32 components and 1,024 UTF-8 bytes, including the filename. Each component is limited to 220 bytes. Managed runner paths retain the seven-component and 220-byte limits. A rejected path now identifies the entry and limit. Moving a ZIP out of Downloads cannot shorten paths inside it.

## Mixed packages and local updates

A local archive, extracted folder and GitHub release ZIP all use the same deployment planner. Confirm each row in Deployment plan. A loose script paired with a loose ASI normally goes to scripts and plugins respectively. Native DLLs default to mods. Explicit runner folders preserve subpaths. Recognized documentation stays in the library for mixed packages. Check for assets or settings marked Library only before approving.

The Dependencies panel distinguishes a requirement from the runner file check. A present file does not guarantee that it is enabled. ModVI reads bounded English README and installation text in the package. It also checks the tagged README and release notes for supported GitHub sources. Recheck refreshes the runner and remote evidence. Reimport a changed archive to refresh its bundled instructions.

To update a local build, open Add mod and choose its new ZIP. ModVI offers Update local package only for a single matching, enabled, unpinned local package with unchanged managed files and all previous destinations retained. Confirm the old package is yours and back up first. The operation preserves settings and records the prior build in version history. Changed files, unrelated collisions or removed paths require separate review. Local packages have no online update feed.

### Optional modvi.toml

Put one UTF-8 modvi.toml at the package root (a wrapper folder is fine). This example declares a version, required dependencies and exact source-to-destination mappings.

```toml
version = "1.2.0"
dependencies = ["VISE", "vise-luau.asi"]

[files]
"Demo.luau" = "scripts/Demo.luau"
"Input.asi" = "plugins/Input.asi"
"Input.ini" = "plugins/Input.ini"
```

Use forward slashes and exact source names relative to the manifest. List every runtime file. Unlisted files remain archived. The only destination roots are mods, plugins and scripts. Unsupported file types, extension changes, duplicate destinations, unsafe paths and missing sources block the plan. Declarations cannot run commands. GitHub tags still control online update checks.

Within the selected source folder, a manifest takes priority over modvi-recipe.json. Without either, a file-specific bundled instruction such as “Copy Demo.asi into plugins” can suggest a destination for a loose ASI. Otherwise ModVI uses folder structure and file types. Tagged documentation can suggest an ASI root during review. It cannot supply arbitrary paths. If a plan is unclear, cancel, select a more specific source folder or provide a manifest and preview it again.

## Import a standalone Lua or Luau ZIP

Choose Add mod → Choose archive or mod file and select the archive. A standalone script may be at the root, inside a wrapper or under scripts. Review the destination under scripts and confirm that documentation stays in the library. A package recipe can also specify scripts as its destination.

If the same script is already present and matches byte for byte, Track existing script registers it after approval without rewriting the file. ModVI can then disable or uninstall that script. A different unmanaged file at that path blocks the import. Review the existing file in Inventory before making a change.

Check VISE and vise-luau.asi and enable the script in your active profile. Avoid running competing scripts that control the same feature.

## Pick components from a collection

Choose Add mod → Import from GitHub and paste the public repository URL. Find collection or release checks for a supported gta6-mod-pack.v1 manifest at the repository root. A release ZIP is not required. Nothing is selected initially.

Select only the components you want. Expand Details and files, check the game build and prerequisites, then Review selection. Resolve missing VISE or PromptHub requirements before installing. ModVI uses the folder containing the runner executable as the base for bin paths. Custom Radio music stays outside deployment. Downloads are pinned to the reviewed commit. Hashes verify consistency with the manifest, not the trustworthiness of code.

Use Group by collection to switch Library layouts. Browse collection adds more components. Each has independent enable, disable, pin, history and removal controls. A shared managed helper stays while another enabled component needs it. External VISE files are never taken over by the collection.

Use Updates → Check mods and VISE to compare installed components by version and file hashes. A changed file can warrant review even if the author kept the same version number. Review the catalog again and approve the components to update. Roll back through Versions. No newly added component is selected automatically.

If a patched component identifies an already managed GitHub original, ModVI can store it as an alternate build. Open the original’s Personal builds tab to switch. Untracked or conflicting binaries must be resolved separately. A local build of a component must contain only that component’s files in their original layout.

## VISE and native play

Use Frameworks → Recheck to inspect core files. Review the runner path and back up the runner before installation. A partial installation or unexpected proxy needs inspection. Compare against the official bundle before retrying.

To play, close ModVI and use the original VODKA launcher. Check Native mods for native DLLs. Vanilla disables managed mods only. Frameworks and external plugins may still load.

## Updates and notifications

Open the bell to review outstanding releases, file conflicts and recovery. Notices reflect the most recent checks for this setup. Selecting a notice opens its review page. Marking it read changes no files.

## Update a mod or framework

In Updates, choose **Check mods and VISE** to refresh. Read the version and choose the workflow you want.

- **Update now** asks once, downloads the single eligible GitHub ZIP, verifies its published checksum and applies a compatible update. Close the game and launcher before confirming. ModVI preserves tracked settings and saves the previous version for rollback.
- **Review first** downloads the package into a preview. Check files, release notes and requirements in Versions. Choose Apply update or Discard. If there are multiple assets or the version order is unclear, open Review options and choose the correct ZIP manually.
- **Add to queue** in Versions is optional. It collects several packages for a batch download. Use Download for review only when you have built a queue.
- **Release notes** on the VISE card shows the publisher’s latest checked release. Use Update VISE for the separate publisher setup. Back up the runner first. A verified cached bundle can be reused. Recheck the installed version after setup.

Quick updates pause for review or stop if destinations, required dependencies detected in the package or installation methods change. Pinned builds, personal builds, local edits and unsupported assets need attention separately. Publisher installers and collection components retain their dedicated workflows.

## Update ModVI

Select the version at the bottom of the sidebar, or its download icon when collapsed. Choose Check now. A newer release also appears on Updates. Review the release notes, approve the download and confirm setup after signature verification. Automatic checks do not authorize installation.

## Backups, changes and recovery

Create and verify a snapshot under Settings → Backup and recovery. This covers database records, profiles and archived packages. Separately protect saves, runner files, artwork, preferences and external installer data.

After interruption, open Changes and review the recovery list. Modified files need individual attention. Compare external edits before adopting or restoring. Restore a trusted snapshot into a new folder and select the restored library. This does not revert the live runner.

Clean start removes managed mods and settings only. Framework files and external installations remain. Removing VISE separately can break dependent mods and cannot be undone through library recovery.

## Troubleshooting

Missing library or runner · Reconnect the original folders in Settings. Avoid creating a new database over an existing collection.

Update unavailable · Check connectivity and retry manually. A failed check can leave earlier notices visible. If verification fails, keep the current version and check the publisher’s release.

Missing files or conflicts · Close the game and launcher. Rescan and check the owner in Inventory. Use the folder icon to inspect the file. Avoid deleting unfamiliar plugins or replacing a shared DLL.

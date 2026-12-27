# ModVI for Windows

## Install or migrate from a preview

Close VODKA and the game. If you already use ModVI, create and verify a library backup in Settings. Save game saves, live configuration files and installer backups separately. Close the old app and run the x64 Setup executable under the same Windows account. Keep your existing library. There is no need to uninstall first.

Builds through 0.9.16.1 require a manual upgrade to a trusted release. The standalone executable shares preferences and library data. To stay standalone, download its replacement separately.

## Connect a runner and library

Open Settings → General → Open setup guide. Select detected VODKA or browse to the folder containing vodka.exe. Choose an empty folder outside the game and runner, or reopen the folder containing modvi.db. Disconnecting a folder leaves its files in place.

Review existing files in Inventory. Use Changes → Track existing files only for files you know belong together. Open Frameworks to inspect VISE. Skip it when the mod author says it is unnecessary.

## Install a mod and review its files

Choose Add mod. Paste a GitHub repository or release link, choose an archive or select an extracted folder. 7Z and RAR require 7-Zip. Review the release, dependency evidence, selected payload and every destination before approval. Unknown compatibility needs your judgment.

Managed deployment copies runtime files to their expected locations. Documentation can stay in the package library. If the layout is ambiguous, select the payload folder using a personal layout recipe. Stop if a destination conflicts with another mod.

For packages that offer publisher setup, follow the author’s migration instructions. Check the installer destination and retain its folder for undo. Verify the result in Library. Only choose managed copying when the author supports it. External setup can write outside ModVI’s recovery coverage.

## VISE and native play

Use Frameworks → Recheck to inspect core files. Review the runner path and back up the runner before installation. A partial installation or unexpected proxy needs inspection. Compare against the official bundle before retrying.

To play, close ModVI and use the original VODKA launcher. Check Native mods for native DLLs. Vanilla disables managed mods only. Frameworks and external plugins may still load.

## Updates and notifications

Open the bell to review outstanding releases, file conflicts and recovery. Notices reflect the most recent checks for this setup. Selecting a notice opens its review page. Marking it read changes no files.

Use Updates → Check now for ModVI or Check mods and VISE for packages. Review release notes and staged files before approving changes. Pinned and personal builds are protected. Publisher updates require a new installer review. App updates verify the downloaded setup before asking to install.

## Backups, changes and recovery

Create and verify a snapshot under Settings → Backup and recovery. This covers database records, profiles and archived packages. Separately protect saves, runner files, artwork, preferences and external installer data.

After interruption, open Changes and review the recovery list. Modified files need individual attention. Compare external edits before adopting or restoring. Restore a trusted snapshot into a new folder and select the restored library. This does not revert the live runner.

Clean start removes managed mods and settings only. Framework files and external installations remain. Removing VISE separately can break dependent mods and cannot be undone through library recovery.

## Troubleshooting

Missing library or runner · Reconnect the original folders in Settings. Avoid creating a new database over an existing collection.

Update unavailable · Check connectivity and retry manually. A failed check can leave earlier notices visible. If verification fails, keep the current version and check the publisher’s release.

Missing files or conflicts · Close the game and launcher. Rescan and check the owner in Inventory. Use the folder icon to inspect the file. Avoid deleting unfamiliar plugins or replacing a shared DLL.

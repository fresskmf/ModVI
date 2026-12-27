# Run in PowerShell 7 after a clean Windows build. Never print secrets.
[CmdletBinding()]
param([switch]$LocalKey)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $version = (Get-Content package.json -Raw | ConvertFrom-Json).version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Stable releases require X.Y.Z' }
    $repo = (Get-Content src-tauri/release-repo.txt -Raw).Trim()
    $dir = "preview/windows/$version"
    $name = "ModVI-$version-x64-Setup.exe"
    $files = @($name,"ModVI-$version-x64.exe")
    $notes = ((Get-Content CHANGELOG.md -Raw) -split '(?m)^## ')[1].Trim()
    if (!$notes.StartsWith("$version ")) { throw 'Check the changelog version.' }
    $lines = @(Get-Content "$dir/SHA256SUMS.txt")
    if ($lines.Count -ne 2) { throw 'Unexpected checksum list' }
    foreach ($file in $files) {
        $hash = (Get-FileHash -LiteralPath "$dir/$file" -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($lines -cnotcontains "$hash  $file") { throw "Checksum mismatch for $file" }
    }
    if ((Get-Item "$dir/ModVI-$version-x64.exe").VersionInfo.ProductVersion -ne $version) { throw 'Wrong app version' }
    if (!$LocalKey -or $env:CI) { throw 'Sign only on the local Windows workstation using -LocalKey.' }
    if ($LocalKey) {
        $keyDir = Join-Path $env:LOCALAPPDATA 'ModVI Signing'
        if ((Get-Content "$keyDir/updater.key.pub" -Raw).Trim() -cne (Get-Content src-tauri/updater.pub -Raw).Trim()) {
            throw 'Local signing identity does not match the app.'
        }
        $password = Get-Content "$keyDir/password.dpapi" -Raw | ConvertTo-SecureString
        $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [Net.NetworkCredential]::new('', $password).Password
        $env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content "$keyDir/updater.key" -Raw).Trim()
    }
    if (!$env:TAURI_SIGNING_PRIVATE_KEY -or !$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) { throw 'Signing credentials are missing' }
    foreach ($file in $files) {
        node node_modules/@tauri-apps/cli/tauri.js signer sign --app-version $version "$dir/$file" | Out-Null
        if ($LASTEXITCODE) { throw "Could not sign $file" }
    }
    $signature = (Get-Content "$dir/$name.sig" -Raw).Trim()
    @{
        version = $version
        notes = $notes
        pub_date = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
        platforms = @{
            'windows-x86_64' = @{
                signature = $signature
                url = "https://github.com/$repo/releases/download/v$version/$name"
            }
        }
    } | ConvertTo-Json -Depth 5 | Set-Content "$dir/latest.json" -Encoding utf8NoBOM
} finally {
    Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY,Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue
    Pop-Location
}

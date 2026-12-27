# Run from a Windows x64 developer environment with npm ci already completed.
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $version = (Get-Content -LiteralPath package.json -Raw | ConvertFrom-Json).version
    $config = Get-Content -LiteralPath src-tauri/tauri.conf.json -Raw | ConvertFrom-Json
    if ($version -ne $config.version -or $config.identifier -ne 'app.modvi.desktop') {
        throw 'Check version and app identity before packaging.'
    }
    if ((rustc -vV) -notcontains 'host: x86_64-pc-windows-msvc') {
        throw 'Use the Windows x64 MSVC toolchain.'
    }
    npm.cmd run tauri build -- --bundles nsis
    if ($LASTEXITCODE -ne 0) { throw 'Tauri packaging failed.' }

    $release = Join-Path $PWD 'src-tauri/target/release'
    $setup = Join-Path $release "bundle/nsis/ModVI_${version}_x64-setup.exe"
    $binary = Join-Path $release 'modvi.exe'
    $label = $version.Replace('+','.')
    $out = Join-Path $PWD "preview/windows/$label"
    New-Item -ItemType Directory -Path $out -Force | Out-Null
    $files = [ordered]@{
        "ModVI-$label-x64-Setup.exe" = $setup
        "ModVI-$label-x64.exe" = $binary
    }
    $checksums = foreach ($name in $files.Keys) {
        $source = Get-Item -LiteralPath $files[$name]
        if ($source.Length -lt 1MB) { throw "Unexpected file size for $name" }
        if ($source.FullName -eq $binary -and $source.VersionInfo.ProductVersion -ne $version) {
            throw 'The executable version differs from package.json.'
        }
        $dest = Join-Path $out $name
        Copy-Item -LiteralPath $source.FullName -Destination $dest
        $sha = [System.Security.Cryptography.SHA256]::Create()
        $stream = [System.IO.File]::OpenRead($dest)
        try {
            $hash = [BitConverter]::ToString($sha.ComputeHash($stream)).Replace("-", "").ToLowerInvariant()
        } finally {
            $stream.Dispose()
            $sha.Dispose()
        }
        "$hash  $name"
    }
    Set-Content -LiteralPath (Join-Path $out 'SHA256SUMS.txt') -Value $checksums -Encoding ASCII
    Write-Output "Windows files ready in $out"
    Write-Output $checksums
} finally {
    Pop-Location
}

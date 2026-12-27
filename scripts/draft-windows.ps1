# PowerShell 7. This command can only create a draft.
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $repo = 'fresskmf/ModVI'
    $head = git rev-parse HEAD
    if (!$head -or (git status --porcelain) -or (git remote get-url origin) -ne "https://github.com/$repo.git") { throw 'Use a clean ModVI checkout.' }
    if ((git ls-remote origin refs/heads/main).Split()[0] -ne $head) { throw 'Push main first.' }
    $version = (Get-Content package.json -Raw | ConvertFrom-Json).version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected X.Y.Z' }
    $dir = "preview/windows/$version"
    npm.cmd run package:windows
    if ($LASTEXITCODE -or (git status --porcelain)) { throw 'Build failed or modified tracked source.' }
    & ./scripts/sign-windows.ps1 -LocalKey
    cargo test --manifest-path src-tauri/Cargo.toml --locked --lib verify_windows_artifacts -- --ignored
    if ($LASTEXITCODE) { throw 'Signature verification failed.' }
    $notes = (Get-Content "$dir/latest.json" -Raw | ConvertFrom-Json).notes
    $files = @("ModVI-$version-x64-Setup.exe","ModVI-$version-x64.exe","ModVI-$version-x64-Setup.exe.sig","ModVI-$version-x64.exe.sig",'SHA256SUMS.txt','latest.json')
    $api = "https://api.github.com/repos/$repo"
    $auth = ("protocol=https`nhost=github.com`npath=$repo.git`n`n" | git credential fill | ConvertFrom-StringData)
    if (!$auth.password) { throw 'Sign in to GitHub with Git Credential Manager first.' }
    $headers = @{Authorization="Bearer $($auth.password)";Accept='application/vnd.github+json';'User-Agent'='ModVI-release'}
    $body = @{tag_name="v$version";target_commitish=$head;name="ModVI $version";body=$notes;draft=$true;prerelease=$false} | ConvertTo-Json
    $release = Invoke-RestMethod -Uri "$api/releases" -Method Post -Headers $headers -MaximumRedirection 0 -ContentType 'application/json; charset=utf-8' -Body $body
    if (!$release.draft -or !$release.id) { throw 'Expected a GitHub draft.' }
    Write-Host "Review draft $($release.html_url)"
    foreach ($file in $files) {
        $path = (Resolve-Path -LiteralPath "$dir/$file").Path
        $digest = 'sha256:' + (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash
        $type = if ($file -eq 'latest.json') { 'application/json' } else { 'application/octet-stream' }
        $asset = Invoke-RestMethod -Method Post -Uri "https://uploads.github.com/repos/$repo/releases/$($release.id)/assets?name=$file" -Headers $headers -MaximumRedirection 0 -InFile $path -ContentType $type
        if ($asset.state -ne 'uploaded' -or $asset.name -cne $file -or $asset.digest -ne $digest -or $asset.size -ne (Get-Item -LiteralPath $path).Length) { throw "Check draft asset $file" }
        Write-Host "Verified $file"
    }
} finally {
    $headers = $auth = $null
    Pop-Location
}

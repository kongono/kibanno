# Kibanno CLI 1-Line Windows Installer — https://kibanno.com/install.ps1
# Usage: irm https://kibanno.com/install.ps1 | iex
$ErrorActionPreference = 'Stop'

$repo = 'kongono/kibanno'
$target = 'x86_64-pc-windows-msvc'
$archive = "kibanno-$target.zip"
$installDir = Join-Path $env:LOCALAPPDATA 'Kibanno\bin'

Write-Host "Installing Kibanno CLI ($target)..." -ForegroundColor Cyan

$release = Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/releases/latest" -Headers @{ 'User-Agent' = 'kibanno-installer' }
$tag = $release.tag_name
if (-not $tag) { throw "Could not determine latest Kibanno release tag." }

$baseUrl = "https://github.com/$repo/releases/download/$tag"
$tmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("kibanno-install-" + [System.Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null

try {
    $zipPath = Join-Path $tmpDir $archive
    $sumsPath = Join-Path $tmpDir 'SHA256SUMS.txt'

    Write-Host "Downloading $tag ($archive)..."
    Invoke-WebRequest -Uri "$baseUrl/$archive" -OutFile $zipPath -UseBasicParsing
    Invoke-WebRequest -Uri "$baseUrl/SHA256SUMS.txt" -OutFile $sumsPath -UseBasicParsing

    $expectedLine = (Get-Content $sumsPath | Where-Object { $_ -match [regex]::Escape($archive) } | Select-Object -First 1)
    if (-not $expectedLine) { throw "SHA256 entry for $archive missing in SHA256SUMS.txt" }
    $expectedHash = ($expectedLine -split '\s+')[0].ToLowerInvariant()
    $actualHash = (Get-FileHash -Path $zipPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($expectedHash -ne $actualHash) {
        throw "SHA-256 verification failed! expected=$expectedHash actual=$actualHash"
    }
    Write-Host "SHA-256 verified ($actualHash)" -ForegroundColor Green

    New-Item -ItemType Directory -Force -Path $installDir | Out-Null
    Expand-Archive -Path $zipPath -DestinationPath $installDir -Force

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (-not $userPath) { $userPath = '' }
    if ($userPath -notlike "*$installDir*") {
        $newPath = if ($userPath) { "$userPath;$installDir" } else { $installDir }
        [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
        $env:Path = "$env:Path;$installDir"
        Write-Host "Added $installDir to your User PATH." -ForegroundColor Yellow
    }

    $bin = Join-Path $installDir 'kibanno.exe'
    Write-Host ""
    Write-Host ("Installed successfully: {0}" -f (& $bin --version)) -ForegroundColor Green
    Write-Host "Get started: kibanno init --url https://yourapp.com/"
} finally {
    Remove-Item -Recurse -Force $tmpDir -ErrorAction SilentlyContinue
}

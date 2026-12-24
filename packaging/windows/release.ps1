<#
.SYNOPSIS
Builds and signs the Windows version of a release.

.DESCRIPTION
Set the new version in Cargo.toml first. Everything in release\<version> is then for GitHub:

    Pulsar.exe   the program
    update.json  tells the users' copies about it

The release notes are in release\notes-<version>.txt. If there are none yet, Notepad opens to write
them. Lines that start with "- " become bullets, and a short line right above them becomes a heading.

release\symbols keeps a .pdb for every version. It turns the addresses in a crash report back into
names and lines, and it cannot be made again.

The key for signing has to be in the environment variable PULSAR_SIGNING_KEY_HEX. It is never shown
or saved.

.EXAMPLE
.\release.bat
#>

$ErrorActionPreference = 'Stop'

$root = (Resolve-Path "$PSScriptRoot\..\..").Path
Set-Location $root

$releases = 'https://github.com/xi94/Pulsar/releases'
$url = "$releases/download/v{version}/Pulsar.exe"

# A build runs code of every package it uses. None of it gets to see the key for signing.
function Invoke-Cargo {
    $key = $env:PULSAR_SIGNING_KEY_HEX
    $env:PULSAR_SIGNING_KEY_HEX = $null

    try {
        & cargo @args
    }
    finally {
        $env:PULSAR_SIGNING_KEY_HEX = $key
    }

    if ($LASTEXITCODE -ne 0) {
        throw "cargo $($args[0]) did not work"
    }
}

# Only this program gets the key.
function Invoke-SignRelease {
    & "$target\debug\sign-release.exe" @args

    if ($LASTEXITCODE -ne 0) {
        throw 'sign-release did not work'
    }
}

function Test-Blank($file) {
    -not (Test-Path $file) -or [string]::IsNullOrWhiteSpace([IO.File]::ReadAllText($file))
}

# Cargo.lock repeats the version, and the build refuses to start while the two differ.
Invoke-Cargo update --quiet --workspace

$version = (Invoke-Cargo pkgid --package pulsar) -replace '.*[#@]'
$target = (Invoke-Cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory
$folder = "$root\release\$version"
$symbols = "$root\release\symbols"
$notes = "$root\release\notes-$version.txt"

# Everything that can be missing is checked before the build, which takes minutes.
if (-not $env:PULSAR_SIGNING_KEY_HEX) {
    throw 'PULSAR_SIGNING_KEY_HEX is not set.'
}
if (Test-Path "$folder\Pulsar.exe") {
    throw "$folder already has a build. Remove the folder if that version was never published."
}

if (Test-Blank $notes) {
    New-Item -ItemType Directory -Force "$root\release" | Out-Null
    New-Item -ItemType File -Force $notes | Out-Null
    Start-Process notepad.exe "`"$notes`""

    Write-Host "Write what is new in version $version in Notepad and save it."
    Write-Host 'Lines that start with "- " become bullets, a short line above them becomes a heading.'
    Read-Host 'Press Enter here when the notes are saved' | Out-Null
}

Invoke-Cargo build --quiet --locked --package updater --bin sign-release
Invoke-SignRelease --check $notes

Write-Host "Building Pulsar $version with these notes:"
Write-Host
Write-Host ([IO.File]::ReadAllText($notes).Trim())
Write-Host

# Messages about a crash name the source file. Without this they would also name this user's folder.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$toolchain = rustc --print sysroot
if ($LASTEXITCODE -ne 0) { throw 'rustc could not tell where it is installed' }

$shortened = "'--remap-path-prefix=$cargoHome=cargo', '--remap-path-prefix=$toolchain=rust'"
$flags = "target.x86_64-pc-windows-msvc.rustflags=[$shortened]"

Invoke-Cargo build --profile dist --locked --package pulsar --config $flags

$built = "$target\dist"

New-Item -ItemType Directory -Force $folder, $symbols | Out-Null
Copy-Item "$built\Pulsar.exe" "$folder\Pulsar.exe"
Copy-Item "$built\Pulsar.pdb" "$symbols\Pulsar-$version.pdb"

Invoke-SignRelease "$folder\Pulsar.exe" $url $notes "$folder\update.json"

Write-Host
Write-Host "Done. Upload everything in $folder to a new GitHub release with the tag v${version}:"
Write-Host "$releases/new?tag=v$version"
Write-Host
Write-Host "The notes for its description are in $notes."
Write-Host "Keep $symbols\Pulsar-$version.pdb, it is needed to read crash reports of this version."

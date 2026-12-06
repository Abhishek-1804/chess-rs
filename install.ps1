# Install chess-rs and chess-cli on Windows, from the latest GitHub release. In PowerShell:
#
#   irm https://raw.githubusercontent.com/Abhishek-1804/chess-rs/main/install.ps1 | iex
#
# For you only, no administrator rights. Run it again to update; your games and settings stay.
# Installs to %LOCALAPPDATA%\Programs\chess-rs, adds a Start-menu entry and puts the folder on
# your PATH (so chess-cli works in new terminals). The download is checked against the
# release's SHA256SUMS before anything is installed.
#
# Options (environment variables):
#   $env:CHESS_RS_VERSION = '0.2.0'       install that version instead of the latest
#   $env:CHESS_RS_RELEASE_URL = '<url>'   where the release files are (a mirror)

& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue' # the progress bar makes downloads very slow
    $repo = 'Abhishek-1804/chess-rs'

    if ($env:CHESS_RS_RELEASE_URL) {
        $base = $env:CHESS_RS_RELEASE_URL.TrimEnd('/')
    } elseif ($env:CHESS_RS_VERSION) {
        $base = "https://github.com/$repo/releases/download/v$($env:CHESS_RS_VERSION.TrimStart('v'))"
    } else {
        $base = "https://github.com/$repo/releases/latest/download"
    }
    if (-not [Environment]::Is64BitOperatingSystem) {
        throw 'chess-rs needs 64-bit Windows.'
    }
    # Windows PowerShell 5.1 may not offer TLS 1.2 by default.
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('chess-rs-' + [guid]::NewGuid())
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        # SHA256SUMS lists every file of the release with its checksum.
        $sums = Join-Path $tmp 'SHA256SUMS'
        try {
            Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS" -OutFile $sums
        } catch {
            throw "Could not download the list of files ($base/SHA256SUMS). Check your internet connection. ($_)"
        }
        $name = $null
        $expected = $null
        foreach ($line in Get-Content $sums) {
            if ($line -match '^([0-9a-fA-F]{64}) [ *]?(chess-rs-[^ /\\]+-windows-x86_64\.zip)$') {
                $expected = $Matches[1]
                $name = $Matches[2]
                break
            }
        }
        if (-not $name) { throw 'This release has no Windows download.' }

        Write-Host "Downloading $name..."
        $zip = Join-Path $tmp $name
        Invoke-WebRequest -UseBasicParsing -Uri "$base/$name" -OutFile $zip
        $actual = (Get-FileHash -Algorithm SHA256 -Path $zip).Hash
        if ($actual -ne $expected.ToUpperInvariant()) {
            throw "$name is damaged or not the published file (checksum mismatch); nothing was installed."
        }

        if (Get-Process -Name 'chess-rs' -ErrorAction SilentlyContinue) {
            throw 'chess-rs is running. Close it, then run this again.'
        }
        Expand-Archive -Path $zip -DestinationPath $tmp -Force
        $from = Join-Path $tmp ($name -replace '\.zip$', '')
        $dest = Join-Path $env:LOCALAPPDATA 'Programs\chess-rs'
        New-Item -ItemType Directory -Path $dest -Force | Out-Null
        Copy-Item -Path (Join-Path $from '*') -Destination $dest -Recurse -Force

        # Start-menu entry.
        $menu = Join-Path ([Environment]::GetFolderPath('Programs')) 'chess-rs.lnk'
        $shell = New-Object -ComObject WScript.Shell
        $link = $shell.CreateShortcut($menu)
        $link.TargetPath = Join-Path $dest 'chess-rs.exe'
        $link.WorkingDirectory = $dest
        $link.Description = 'Play chess'
        $link.Save()

        # chess-cli on the PATH, for new terminals.
        $path = [Environment]::GetEnvironmentVariable('Path', 'User')
        $parts = if ($path) { $path -split ';' | Where-Object { $_ } } else { @() }
        if ($parts -notcontains $dest) {
            [Environment]::SetEnvironmentVariable('Path', (($parts + $dest) -join ';'), 'User')
        }

        Write-Host "Installed chess-rs in $dest."
        Write-Host 'Start it from the Start menu. chess-cli works in new terminals.'
        Write-Host 'To remove it later: in chess-rs, About chess-rs > Uninstall, or run: chess-cli uninstall --yes'
    } finally {
        Remove-Item -Path $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
}

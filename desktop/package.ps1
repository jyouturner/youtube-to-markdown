# Builds dist\yt2md-windows-x64.zip: the Rune app plus its own Python, ffmpeg, ffprobe and
# Deno. Everything is downloaded into build\; nothing is installed on this PC.
#
#   powershell -ExecutionPolicy Bypass -File package.ps1
#
# Needs 64-bit Windows, uv, Rust, and Visual Studio's "Desktop development with C++".
# The zip isn't signed, so Windows warns people who open it.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'  # the progress bar makes downloads very slow
$Here = $PSScriptRoot
$Build = Join-Path $Here 'build'
$Dist = Join-Path $Here 'dist'
$App = Join-Path $Dist 'yt2md'
$Engine = Join-Path $App 'engine'
$PythonVersion = '3.12.13'
Set-Location $Here

function Say($what) { Write-Host "`n== $what" }
# PowerShell carries on after a program fails, unless told not to.
function Run {
    $program, $rest = $args
    & $program @rest
    if ($LASTEXITCODE -ne 0) { throw "$program failed with exit code $LASTEXITCODE" }
}

if (Test-Path $App) { Remove-Item -Recurse -Force $App }
New-Item -ItemType Directory -Force "$Build\downloads", "$Engine\bin" | Out-Null

Say 'Tools'
foreach ($line in Get-Content packaging\tools-windows.txt) {
    if (-not $line.Trim() -or $line.StartsWith('#')) { continue }
    $name, $version, $sha, $programs, $url = -split $line
    $zip = "$Build\downloads\$name-$version.zip"
    if (-not (Test-Path $zip)) {
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile "$zip.part"
        Move-Item "$zip.part" $zip
    }
    if ((Get-FileHash -Algorithm SHA256 $zip).Hash -ne $sha) {
        throw "${name}: the checksum doesn't match. Delete $zip and look into it."
    }
    $out = "$Build\$name"
    if (Test-Path $out) { Remove-Item -Recurse -Force $out }
    Expand-Archive $zip $out
    foreach ($program in $programs -split ',') {
        $found = @(Get-ChildItem -Recurse -File $out -Filter $program)
        if ($found.Count -ne 1) { throw "$program isn't in the $name download" }
        Copy-Item $found[0].FullName "$Engine\bin"
    }
    Write-Host "$name $version"
}

Say "Python $PythonVersion and the locked packages"
$env:UV_CACHE_DIR = "$Build\uv-cache"
$env:UV_PYTHON_INSTALL_DIR = "$Build\python"
$Build64 = "cpython-$PythonVersion-windows-x86_64-none"
Run uv python install --no-bin --quiet $Build64
Copy-Item -Recurse "$Build\python\$Build64" "$Engine\python"
$Py = "$Engine\python\python.exe"
Run uv export --project .. --frozen --no-dev --no-emit-project --quiet --output-file "$Build\requirements.txt" | Out-Null
Run uv pip install --python $Py --break-system-packages --link-mode copy --require-hashes --quiet -r "$Build\requirements.txt"

# Several packages need Microsoft's C++ runtime, which a new PC may not have. Microsoft
# allows shipping these files beside the program that uses them.
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (-not (Test-Path $vswhere)) { throw 'Visual Studio is missing.' }
$vs = & $vswhere -latest -products * -property installationPath
$redist = Get-ChildItem "$vs\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT" |
    Sort-Object { [version]$_.Parent.Parent.Name } | Select-Object -Last 1
if (-not $redist) { throw "Visual Studio's C++ runtime files are missing." }
Copy-Item "$($redist.FullName)\*.dll" "$Engine\python" -Force
Copy-Item "$($redist.Parent.FullName)\Microsoft.VC*.OpenMP\*.dll" "$Engine\python" -Force

$lib = "$Engine\python\Lib"
$unused = @('test', 'idlelib', 'tkinter', 'turtledemo', 'ensurepip') | ForEach-Object { "$lib\$_" }
# Scripts\ holds launchers with this PC's paths in them.
$unused += @('include', 'libs', 'tcl', 'Scripts') | ForEach-Object { "$Engine\python\$_" }
$unused += @(Get-ChildItem "$lib\site-packages" -Filter 'pip*' | ForEach-Object { $_.FullName })
$unused += @(Get-ChildItem "$Engine\python\DLLs\*" -Include '_tkinter*', 'tcl*', 'tk*' | ForEach-Object { $_.FullName })
$unused | Where-Object { Test-Path $_ } | Remove-Item -Recurse -Force
Copy-Item ..\youtube_to_markdown.py, ..\LICENSE, packaging\THIRD-PARTY.md, packaging\tools-windows.txt $Engine
Get-ChildItem -Recurse -Directory $Engine -Filter '__pycache__' | Remove-Item -Recurse -Force
# Compiled now, so that the app never writes into its own folder. A few packages ship
# templates that aren't valid Python; those are skipped with a message.
& $Py -m compileall -q -j 4 -s $Engine -p engine --invalidation-mode unchecked-hash $lib
Run $Py -B packaging\check_windows_runtime.py

Say 'App'
# crt-static: the app must start on a PC without Microsoft's C++ runtime.
$env:RUSTFLAGS = "-C target-feature=+crt-static --remap-path-prefix=$env:USERPROFILE=build"
Run cargo build --release --locked
Copy-Item target\release\yt2md-desktop.exe "$App\yt2md.exe"
Copy-Item packaging\README-windows.txt "$App\README.txt"

Say 'Zip'
$out = Join-Path $Dist 'yt2md-windows-x64.zip'
if (Test-Path $out) { Remove-Item $out }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($App, $out, 'Optimal', $true)
$files = Get-ChildItem -Recurse -File $App
$longest = ($files | ForEach-Object { $_.FullName.Length - $Dist.Length - 1 } | Measure-Object -Maximum).Maximum
Write-Host ('{0:N0} MB unpacked, {1:N0} MB zipped, longest path {2} characters' -f `
    (($files | Measure-Object Length -Sum).Sum / 1MB), ((Get-Item $out).Length / 1MB), $longest)

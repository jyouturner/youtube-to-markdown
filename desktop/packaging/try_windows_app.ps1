# Draws the main screens of a packaged app, then opens it for real, checks that its engine
# starts and that both stop when the app does.
#
#   try_windows_app.ps1 <app folder> <library to show> <folder for the pictures>
param([string]$App, [string]$Library, [string]$Out)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Out, $Library | Out-Null
$Out = (Resolve-Path $Out).Path
$exe = Join-Path (Resolve-Path $App).Path 'yt2md.exe'
$env:YT2MD_DATA = (Resolve-Path $Library).Path
$env:PYTHON_DOTENV_DISABLED = '1'
$bad = @()

foreach ($scene in 'library', 'reader', 'subscriptions', 'activity', 'settings', 'setup', 'add') {
    $png = Join-Path $Out "$scene.png"
    $p = Start-Process $exe -PassThru -ArgumentList '--snap', "`"$png`"", '--scene', $scene, '--settle' `
        -RedirectStandardError (Join-Path $Out "$scene.txt")
    $null = $p.Handle  # or ExitCode stays empty
    if (-not $p.WaitForExit(90000)) { $p.Kill(); $bad += "$scene took too long" }
    elseif ($p.ExitCode -ne 0 -or -not (Test-Path $png)) { $bad += "$scene exited with $($p.ExitCode)" }
    Write-Host "$scene done"
}

function Engines { @(Get-CimInstance Win32_Process -Filter "Name='python.exe'" | Where-Object { $_.CommandLine -match ' engine ' }) }
$p = Start-Process $exe -PassThru
$until = (Get-Date).AddSeconds(60)
while ((Engines).Count -eq 0 -and -not $p.HasExited -and (Get-Date) -lt $until) { Start-Sleep 1 }
Start-Sleep 10
$p.Refresh()
Write-Host "App running: $(-not $p.HasExited), window: '$($p.MainWindowTitle)', engines: $((Engines).Count)"
if ($p.HasExited) { $bad += "the app closed by itself ($($p.ExitCode))" }
elseif (-not $p.MainWindowTitle) { $bad += 'the app has no window' }
if ((Engines).Count -ne 1) { $bad += "$((Engines).Count) engines running, not 1" }
$consoles = @(Get-Process | Where-Object { $_.ProcessName -match '^(python|ffmpeg|conhost|cmd)$' -and $_.MainWindowTitle })
if ($consoles) { $bad += "extra windows: $($consoles.MainWindowTitle -join ', ')" }
try {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
    [Drawing.Graphics]::FromImage($bmp).CopyFromScreen(0, 0, 0, 0, $bmp.Size)
    $bmp.Save((Join-Path $Out 'screen.png'))
} catch { Write-Host "No picture of the screen: $_" }
if (-not $p.HasExited) { $p.Kill() }
Start-Sleep 8
if ((Engines).Count) { $bad += 'the engine outlived the app' }
Get-Content (Join-Path $env:YT2MD_DATA 'logs\engine.log') -Tail 30 -ErrorAction SilentlyContinue
if ($bad) { throw ($bad -join '; ') }
Write-Host 'All passed'

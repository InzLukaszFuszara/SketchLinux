# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Window smoke test on Windows (the M0 exit criterion of packaging/smoke-test.sh): starts the
# installed program in the given language, waits for a window titled "SketchLinux", checks
# that it keeps running and saves a screenshot of the screen.
# Usage: window-test.ps1 -Program <sketchlinux.exe> -Language pl -Screenshot smoke-windows-pl.png
param(
  [Parameter(Mandatory)] [string] $Program,
  [Parameter(Mandatory)] [string] $Language,
  [Parameter(Mandatory)] [string] $Screenshot
)
$ErrorActionPreference = "Stop"
$env:LANGUAGE = $Language
$env:SKETCHLINUX_NO_WELCOME = "1"
$env:SKETCHLINUX_NO_RECOVERY = "1"
$log = [IO.Path]::ChangeExtension($Screenshot, ".log")
$app = Start-Process -FilePath $Program -PassThru -RedirectStandardError $log
try {
  for ($i = 0; $i -lt 60; $i++) {
    Start-Sleep -Seconds 1
    $app.Refresh()
    if ($app.HasExited) { Get-Content $log; throw "SketchLinux exited with code $($app.ExitCode)" }
    if ($app.MainWindowTitle -eq "SketchLinux") {
      Start-Sleep -Seconds 5 # let the first frame render
      $app.Refresh()
      if ($app.HasExited) { Get-Content $log; throw "SketchLinux exited" }
      Add-Type -AssemblyName System.Windows.Forms, System.Drawing
      $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
      $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
      $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
      $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
      $bitmap.Save($Screenshot, [System.Drawing.Imaging.ImageFormat]::Png)
      Write-Output "window 'SketchLinux' is open ($Language); screenshot: $Screenshot"
      exit 0
    }
  }
  Get-Content $log
  throw "no window titled 'SketchLinux' within 60 s"
} finally {
  if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
}

# Abre o Klyn instalável de verdade (WebView2) e confere a intro por captura de quadros.
# Uso: pwsh scripts/desktop/e2e-intro.ps1 -Exe target/release/klyn-desktop.exe -Out e2e-intro [-AnimationsOff]
param(
  [Parameter(Mandatory = $true)][string]$Exe,
  [string]$Out = "e2e-intro",
  [switch]$AnimationsOff
)
$ErrorActionPreference = "Stop"

Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Spi { [DllImport("user32.dll", SetLastError=true)] public static extern bool SystemParametersInfo(uint a, uint b, IntPtr c, uint d); }
"@
# SPI_SETCLIENTAREAANIMATION = 0x1043: é o "Mostrar animações no Windows" (liga/desliga).
$value = if ($AnimationsOff) { [IntPtr]0 } else { [IntPtr]1 }
[void][Spi]::SystemParametersInfo(0x1043, 0, $value, 2)

# Perfil novo do WebView2: simula instalação nova, sem nenhuma preferência salva.
$profile = Join-Path $env:RUNNER_TEMP ("klyn-e2e-" + [guid]::NewGuid())
$env:WEBVIEW2_USER_DATA_FOLDER = $profile
# A porta de depuração vem do tauri.e2e.conf.json (additionalBrowserArgs); o Tauri ignora a variável de ambiente.
$proc = Start-Process -FilePath $Exe -PassThru
try {
  Start-Sleep -Seconds 15
  Write-Host "klyn-desktop vivo: $(-not $proc.HasExited)"
  # Diagnóstico: o argumento de depuração chegou ao WebView2? Alguma porta está escutando?
  Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -notmatch "--type=" } | Select-Object -First 1 |
    ForEach-Object { $_.CommandLine -split " --" | ForEach-Object { Write-Host ("webview2 arg: --" + $_) } }
  Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue | Where-Object { $_.LocalPort -ge 9000 -and $_.LocalPort -lt 10000 } |
    ForEach-Object { Write-Host "escutando: $($_.LocalAddress):$($_.LocalPort) pid $($_.OwningProcess)" }
  node scripts/desktop/e2e-intro.mjs 9222 $Out
  if ($LASTEXITCODE -ne 0) { throw "e2e da intro falhou (animações do Windows desligadas: $AnimationsOff)" }
} finally {
  if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
  [void][Spi]::SystemParametersInfo(0x1043, 0, [IntPtr]1, 2)
}

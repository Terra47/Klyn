# Mede o consumo do próprio Klyn em repouso: CPU e RAM da árvore de processos (app + WebView2).
# Uso: pwsh scripts/measure-budget.ps1 -Exe target/release/klyn-desktop.exe [-Enforce]
# Orçamento (Fase 4, decisão da Terra em 2026-11-02): vale para o processo Rust (klyn-desktop.exe):
# < 1 % de CPU (da máquina) e <= 150 MB de RAM em repouso. A árvore com WebView2 só é informada.
param(
  [Parameter(Mandatory = $true)][string]$Exe,
  [int]$WarmupSeconds = 20,
  [int]$MeasureSeconds = 60,
  [double]$MaxCpuPercent = 1.0,
  [double]$MaxRamMb = 150.0,
  [switch]$Enforce
)
$ErrorActionPreference = "Stop"

function Get-Tree([int]$rootPid) {
  $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId
  $ids = [System.Collections.Generic.HashSet[int]]::new()
  [void]$ids.Add($rootPid)
  do {
    $grew = $false
    foreach ($p in $all) {
      if ($ids.Contains([int]$p.ParentProcessId) -and $ids.Add([int]$p.ProcessId)) { $grew = $true }
    }
  } while ($grew)
  return $ids
}

function Sample([int]$rootPid) {
  $cpu = [TimeSpan]::Zero; $ws = 0L; $n = 0
  $rootCpu = [TimeSpan]::Zero; $rootWs = 0L
  foreach ($id in (Get-Tree $rootPid)) {
    $p = Get-Process -Id $id -ErrorAction SilentlyContinue
    if ($p) {
      $cpu += $p.TotalProcessorTime; $ws += $p.WorkingSet64; $n++
      if ($id -eq $rootPid) { $rootCpu = $p.TotalProcessorTime; $rootWs = $p.WorkingSet64 }
    }
  }
  [pscustomobject]@{ Cpu = $cpu; WorkingSet = $ws; Count = $n; RootCpu = $rootCpu; RootWorkingSet = $rootWs }
}

try {
  $proc = Start-Process -FilePath $Exe -PassThru
} catch {
  # Diagnóstico do erro "side-by-side": mostra o que o carregador reclamou.
  Write-Host "Falha ao iniciar: $_"
  Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'SideBySide' } -MaxEvents 5 -ErrorAction SilentlyContinue |
    ForEach-Object { Write-Host $_.Message }
  throw
}
try {
  Start-Sleep -Seconds $WarmupSeconds
  if ($proc.HasExited) { throw "o Klyn encerrou durante o aquecimento (código $($proc.ExitCode))" }
  $a = Sample $proc.Id; $t0 = Get-Date
  Start-Sleep -Seconds $MeasureSeconds
  $b = Sample $proc.Id; $t1 = Get-Date
  $wall = ($t1 - $t0).TotalSeconds
  $cores = [Environment]::ProcessorCount
  $cpuPct = (($b.Cpu - $a.Cpu).TotalSeconds / ($wall * $cores)) * 100.0
  $ramMb = $b.WorkingSet / 1MB
  $rootCpuPct = (($b.RootCpu - $a.RootCpu).TotalSeconds / ($wall * $cores)) * 100.0
  $rootRamMb = $b.RootWorkingSet / 1MB
  $line = "Processo Rust (klyn-desktop.exe): CPU {0:N2} % da maquina, RAM {1:N0} MB. Arvore completa com WebView2 ({2} processos): CPU {3:N2} %, RAM {4:N0} MB. Nucleos: {5}, janela de {6:N0} s" -f $rootCpuPct, $rootRamMb, $b.Count, $cpuPct, $ramMb, $cores, $wall
  Write-Host $line
  if ($env:GITHUB_STEP_SUMMARY) {
    "### Consumo do Klyn em repouso`n`n$line`n`nOrcamento (vale para o processo Rust): CPU < $MaxCpuPercent %, RAM <= $MaxRamMb MB. A arvore com WebView2 e so informativa." | Out-File -Append -Encoding utf8 $env:GITHUB_STEP_SUMMARY
  }
  $over = @()
  if ($rootCpuPct -ge $MaxCpuPercent) { $over += "CPU $([math]::Round($rootCpuPct,2)) % >= $MaxCpuPercent %" }
  if ($rootRamMb -gt $MaxRamMb) { $over += "RAM $([math]::Round($rootRamMb)) MB > $MaxRamMb MB" }
  if ($over.Count -gt 0) {
    $msg = "Processo Rust acima do orcamento: " + ($over -join "; ")
    if ($Enforce) { throw $msg } else { Write-Host "::warning::$msg" }
  }
} finally {
  if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
  Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Where-Object { $_.StartTime -gt (Get-Date).AddMinutes(-5) } | Stop-Process -Force -ErrorAction SilentlyContinue
}

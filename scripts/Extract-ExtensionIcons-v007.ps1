# Extrai as imagens PNG ja embutidas no ICO original aprovado.
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$source=Join-Path $root 'assets\fluxodm.ico'
$target=Join-Path $root 'browser-extension\icons'
New-Item -ItemType Directory -Path $target -Force | Out-Null
$bytes=[IO.File]::ReadAllBytes($source)
if($bytes.Length -lt 6){throw 'Arquivo .ico invalido'}
$n=[BitConverter]::ToUInt16($bytes,4)
$found=@{}
for($i=0;$i -lt $n;$i++){
 $offset=6+16*$i
 $width=[int]$bytes[$offset]
 if($width -eq 0){$width=256}
 if($width -notin @(16,32,48,128)){continue}
 $length=[int][BitConverter]::ToUInt32($bytes,$offset+8)
 $start=[int][BitConverter]::ToUInt32($bytes,$offset+12)
 if($length -le 0 -or $start -lt 0 -or $start+$length -gt $bytes.Length){throw 'Entrada ICO fora dos limites'}
 if($bytes[$start] -ne 137 -or $bytes[$start+1] -ne 80){throw "Formato PNG ausente: $width"}
 $png=New-Object byte[] $length
 [Array]::Copy($bytes,$start,$png,0,$length)
 $out=Join-Path $target "icon$width.png"
 [IO.File]::WriteAllBytes($out,$png)
 $found["$width"]=$true
 Write-Output "OK $width px: $out"
}
if($found.Count -ne 4){throw 'Icones incompletos'}

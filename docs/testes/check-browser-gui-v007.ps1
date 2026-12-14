# Manipula exclusivamente janelas geradas no teste de integracao v0.0.7.
[CmdletBinding()]
param(
 [Parameter(Mandatory=$true)][ValidateSet('Reset','Start','Close')][string]$Action,
 [string]$Url='',
 [string]$Output='',
 [int]$ExpectedPid=0
)
$ErrorActionPreference='Stop'
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class FdmBrowserGui {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls,string title);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr hwnd,int id);
 [DllImport("user32.dll", EntryPoint="SendMessageW", CharSet=CharSet.Unicode)] public static extern IntPtr SendText(IntPtr hwnd,uint msg,IntPtr wp,StringBuilder text);
 [DllImport("user32.dll", EntryPoint="SendMessageW", CharSet=CharSet.Unicode)] public static extern IntPtr SetText(IntPtr hwnd,uint msg,IntPtr wp,string text);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd,uint msg,IntPtr wp,IntPtr lp);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd,out uint pid);
}
'@
$title='FluxoDM v0.0.7 - Navegadores'
$dlgTitle='Informa'+[char]0x00e7+[char]0x00e3+'o do arquivo de download'
$main=[FdmBrowserGui]::FindWindowW('FluxoDM.Native',$title)
$dialog=[FdmBrowserGui]::FindWindowW('FluxoDM.Native',$dlgTitle)
function Field([IntPtr]$win,[int]$id) {
 $ctl=[FdmBrowserGui]::GetDlgItem($win,$id)
 if($ctl -eq [IntPtr]::Zero) {throw "Campo $id ausente"}
 $buf=[Text.StringBuilder]::new(8192)
 [void][FdmBrowserGui]::SendText($ctl,0x000d,[IntPtr]8192,$buf)
 return $buf.ToString()
}
function Check-Owner([IntPtr]$win) {
 [uint32]$procId=0
 [void][FdmBrowserGui]::GetWindowThreadProcessId($win,[ref]$procId)
 if($ExpectedPid -le 0 -or $procId -ne $ExpectedPid) {throw "Janela de processo nao esperado: PID=$procId esperado=$ExpectedPid"}
 $process=Get-Process -Id $procId -ErrorAction Stop
 $expected=Join-Path (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path 'target\release-v007\release\fluxodm.exe'
 if($process.Path -ne $expected) {throw "Instancia nao pertence a build em teste: $($process.Path)"}
 return $process
}
if($Action -eq 'Reset') {
 if($main -eq [IntPtr]::Zero) {Write-Output 'RESET: nenhuma instancia'; exit 0}
 $process=Check-Owner $main
 if($dialog -ne [IntPtr]::Zero) {
  $existing=Field $dialog 301
  if(-not $existing.StartsWith('http://127.0.0.1:19987/')) {throw "Dialogo nao pertence ao teste, nao interferir: $existing"}
  [void][FdmBrowserGui]::PostMessage($dialog,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
  Start-Sleep -Milliseconds 300
 }
 [void][FdmBrowserGui]::PostMessage($main,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
 if(-not $process.WaitForExit(12000)) {throw 'Janela permaneceu aberta; nao forcar fechamento'}
 Write-Output 'RESET: instancia de teste encerrada normalmente'
 exit 0
}
if($main -eq [IntPtr]::Zero) {throw 'Janela principal ausente'}
$null=Check-Owner $main
if($Action -eq 'Start') {
 if(-not $Url.StartsWith('http://127.0.0.1:19987/')) {throw 'URL de teste obrigatoria'}
 if($dialog -eq [IntPtr]::Zero) {throw 'Janela de confirmacao ausente'}
 $actual=Field $dialog 301
 if($actual -ne $Url) {throw "URL divergente: $actual"}
 if(-not $Output) {throw 'Output ausente'}
 $path=[IO.Path]::GetFullPath($Output)
 $testArea=[IO.Path]::GetFullPath((Join-Path (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path 'target\browser-test-v007\downloads'))
 if(-not $path.StartsWith($testArea+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)) {throw 'Destino fora da pasta de testes'}
 [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($path)) | Out-Null
 if(Test-Path $path) {Remove-Item -LiteralPath $path -Force}
 $outfield=[FdmBrowserGui]::GetDlgItem($dialog,306)
 [void][FdmBrowserGui]::SetText($outfield,0x000c,[IntPtr]::Zero,$path)
 if((Field $dialog 306) -ne $path) {throw 'Destino nao atualizado'}
 [void][FdmBrowserGui]::PostMessage($dialog,0x111,[IntPtr]312,[IntPtr]::Zero)
 Write-Output "START: $actual -> $path"
} elseif($Action -eq 'Close') {
 if($dialog -ne [IntPtr]::Zero) {
  $existing=Field $dialog 301
  if(-not $existing.StartsWith('http://127.0.0.1:19987/')) {throw 'Dialogo nao pertence ao teste'}
  [void][FdmBrowserGui]::PostMessage($dialog,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
  Start-Sleep -Milliseconds 200
 }
 [void][FdmBrowserGui]::PostMessage($main,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
 Write-Output 'CLOSE: solicitado'
}

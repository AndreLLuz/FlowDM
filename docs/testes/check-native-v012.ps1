# Teste E2E isolado do host Native Messaging e janela Win32.
# Sem Registro, sem instalar extensao e sem tocar no perfil real.
$ErrorActionPreference='Stop'
$project=(Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$release=Join-Path $project 'target\release-v012\release'
$sandbox=Join-Path $project ('target\v012-e2e-'+[Guid]::NewGuid().ToString('N'))
$appdir=Join-Path $sandbox 'app'
$profile=Join-Path $sandbox 'profile'
$appdata=Join-Path $sandbox 'appdata'
$app=Join-Path $appdir 'fluxodm.exe'
$hostExe=Join-Path $appdir 'fluxodm-native-host.exe'
$id='hoijmklneijgogldgnhekipgponlhpph'
$origin="chrome-extension://$id/"
foreach($file in 'fluxodm.exe','fluxodm-native-host.exe') {
 if(-not(Test-Path (Join-Path $release $file))) {throw "Compilar release antes: $file"}
}
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class FdmWin {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls,string title);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr hwnd,int id);
 [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageW")] public static extern IntPtr SendMessageText(IntPtr hwnd,uint msg,IntPtr wparam,[Out] StringBuilder text);
 [DllImport("user32.dll",EntryPoint="SendMessageW")] public static extern IntPtr SendMessage(IntPtr hwnd,uint msg,IntPtr wparam,IntPtr lparam);
}
'@
$title='Flux Download Manager v0.1.2'
$dialogTitle='Informa'+[char]0x00E7+[char]0x00E3+'o do arquivo de download'
if([FdmWin]::FindWindowW('FluxoDM.Native',$title) -ne [IntPtr]::Zero) {throw 'Outra janela 0.0.9 ja aberta: teste abortado para nao interferir.'}
New-Item -ItemType Directory -Force -Path $appdir,$profile,(Join-Path $profile 'Downloads'),$appdata | Out-Null
Copy-Item (Join-Path $release 'fluxodm.exe') $app -Force
Copy-Item (Join-Path $release 'fluxodm-native-host.exe') $hostExe -Force
& (Join-Path $project 'scripts\Prepare-NativeHost-v010.ps1') -ExtensionIds $id -TargetDir $appdir -Force | Out-Null
if($LASTEXITCODE -and $LASTEXITCODE -ne 0){throw 'Manifesto nao criado'}
$manifest=Get-Content (Join-Path $appdir 'native-host.json') -Raw|ConvertFrom-Json
if($manifest.name -ne 'br.com.fluxodm.bridge') {throw 'Manifesto invalido'}
function Wait-Window([string]$windowTitle,[int]$seconds=12) {
 $limit=[DateTime]::UtcNow.AddSeconds($seconds)
 while([DateTime]::UtcNow -lt $limit) {
   $h=[FdmWin]::FindWindowW('FluxoDM.Native',$windowTitle)
   if($h -ne [IntPtr]::Zero){return $h}
   Start-Sleep -Milliseconds 120
 }
 throw "Janela nao apareceu: $windowTitle"
}
function Get-Field([IntPtr]$dialog,[int]$id) {
 $field=[FdmWin]::GetDlgItem($dialog,$id)
 if($field -eq [IntPtr]::Zero){throw "Campo nao encontrado: $id"}
 $buf=New-Object System.Text.StringBuilder 8192
 [void][FdmWin]::SendMessageText($field,0x000d,[IntPtr]8192,$buf)
 return $buf.ToString()
}
function Read-Exact([IO.Stream]$stream,[int]$count) {
 $buffer=New-Object byte[] $count
 $offset=0
 while($offset -lt $count){
  $task=$stream.ReadAsync($buffer,$offset,$count-$offset)
  if(-not $task.Wait(12000)){throw 'Timeout no Native Messaging'}
  $num=$task.Result
  if($num -eq 0){throw 'Host fechou stdout sem responder'}
  $offset+=$num
 }
 return ,$buffer
}
function Invoke-Host($request) {
 $psi=New-Object Diagnostics.ProcessStartInfo
 $psi.FileName=$hostExe
 $psi.Arguments=$origin
 $psi.WorkingDirectory=$appdir
 $psi.UseShellExecute=$false
 $psi.CreateNoWindow=$true
 $psi.RedirectStandardInput=$true
 $psi.RedirectStandardOutput=$true
 $psi.RedirectStandardError=$true
 $psi.EnvironmentVariables['USERPROFILE']=$profile
 $psi.EnvironmentVariables['LOCALAPPDATA']=$appdata
 $p=[Diagnostics.Process]::Start($psi)
 try {
  $json=$request|ConvertTo-Json -Compress -Depth 4
  $bytes=[Text.Encoding]::UTF8.GetBytes($json)
  $prefix=[BitConverter]::GetBytes([uint32]$bytes.Length)
  $p.StandardInput.BaseStream.Write($prefix,0,4)
  $p.StandardInput.BaseStream.Write($bytes,0,$bytes.Length)
  $p.StandardInput.BaseStream.Flush()
  $head=Read-Exact $p.StandardOutput.BaseStream 4
  $size=[BitConverter]::ToUInt32($head,0)
  if($size -lt 1 -or $size -gt 65536){throw "Tamanho invalido: $size"}
  $answer=Read-Exact $p.StandardOutput.BaseStream ([int]$size)
  $response=[Text.Encoding]::UTF8.GetString($answer)|ConvertFrom-Json
  $p.StandardInput.Close()
  if(-not $p.WaitForExit(10000)){throw 'Host nao encerrou'}
  if($p.ExitCode -ne 0){throw "Host retornou codigo $($p.ExitCode)"}
  return $response
 } finally {
  if(-not $p.HasExited) {$p.Kill()}
  $p.Dispose()
 }
}
function Close-Program([IntPtr]$dialog,[IntPtr]$main,[Diagnostics.Process]$process) {
 if($dialog -ne [IntPtr]::Zero){[void][FdmWin]::SendMessage($dialog,0x10,[IntPtr]::Zero,[IntPtr]::Zero)}
 if($main -ne [IntPtr]::Zero){[void][FdmWin]::SendMessage($main,0x111,[IntPtr]199,[IntPtr]::Zero)}
 if($process -and -not $process.WaitForExit(15000)) {$process.Kill();throw 'FluxoDM nao encerrou normalmente'}
}
$gui=$null
try {
 $psi=New-Object Diagnostics.ProcessStartInfo
 $psi.FileName=$app
 $psi.WorkingDirectory=$appdir
 $psi.UseShellExecute=$false
 $psi.EnvironmentVariables['USERPROFILE']=$profile
 $psi.EnvironmentVariables['LOCALAPPDATA']=$appdata
 $gui=[Diagnostics.Process]::Start($psi)
 $main=Wait-Window $title
 if(@(Get-ChildItem (Join-Path $profile 'Downloads') -Directory).Count -ne 0){throw 'Installed app created categories on startup'}
 Write-Output 'INSTALLED_STARTUP_CREATES_NO_CATEGORY_FOLDERS=PASS'
 $hello=Invoke-Host @{version=1;type='hello'}
 if(-not $hello.ok){throw 'Falha no handshake'}
 $invalid=Invoke-Host @{version=1;type='download';url='file:///C:/segredo.txt'}
 if($invalid.ok){throw 'Host aceitou URL file:'}
 $url='https://example.org/fluxodm-v009-aceite.zip'
 $result=Invoke-Host @{version=1;type='download';url=$url}
 if(-not $result.ok){throw "Falha IPC: $($result.error)"}
 $dialog=Wait-Window $dialogTitle
 $actual=Get-Field $dialog 301
 if($actual -ne $url){throw "URL no dialogo difere: $actual"}
 $output=Get-Field $dialog 306
 if(-not $output.EndsWith('fluxodm-v009-aceite.zip')){throw "Destino inesperado: $output"}
 $busy=Invoke-Host @{version=1;type='download';url='https://example.org/segundo.zip'}
 if($busy.ok){throw 'Host sobrescreveu dialogo ocupado'}
 if((Get-Field $dialog 301) -ne $url){throw 'Dialogo existente foi sobrescrito'}
 Close-Program $dialog $main $gui
 $gui=$null
 # Segunda instancia com --url: deve encaminhar a URL para a janela principal aberta e sair.
 $psi=New-Object Diagnostics.ProcessStartInfo
 $psi.FileName=$app
 $psi.WorkingDirectory=$appdir
 $psi.UseShellExecute=$false
 $psi.EnvironmentVariables['USERPROFILE']=$profile
 $psi.EnvironmentVariables['LOCALAPPDATA']=$appdata
 $gui=[Diagnostics.Process]::Start($psi)
 $main=Wait-Window $title
 $secondUrl='https://example.org/fluxodm-v012-segunda-instancia.zip'
 $psi2=New-Object Diagnostics.ProcessStartInfo
 $psi2.FileName=$app
 $psi2.Arguments='--url "'+$secondUrl+'"'
 $psi2.WorkingDirectory=$appdir
 $psi2.UseShellExecute=$false
 $psi2.EnvironmentVariables['USERPROFILE']=$profile
 $psi2.EnvironmentVariables['LOCALAPPDATA']=$appdata
 $second=[Diagnostics.Process]::Start($psi2)
 if(-not $second.WaitForExit(8000)){$second.Kill();throw 'Segunda instancia nao encerrou'}
 if($second.ExitCode -ne 0){throw "Segunda instancia retornou $($second.ExitCode)"}
 $second.Dispose()
 $dialog=Wait-Window $dialogTitle
 if((Get-Field $dialog 301) -ne $secondUrl){throw 'Segunda instancia nao encaminhou a URL'}
 $running=@(Get-Process -Name 'fluxodm' -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq $app})
 if($running.Count -ne 1){throw "Esperada uma instancia do app; encontrado $($running.Count)"}
 Write-Output 'PASS: segunda instancia --url encaminha link e encerra sem duplicar o app'
 Close-Program $dialog $main $gui
 $gui=$null
 # App fechado: o host deve abrir uma nova janela com o link solicitado.
 $coldUrl='https://example.org/fluxodm-v009-cold.pdf'
 $coldResult=Invoke-Host @{version=1;type='download';url=$coldUrl}
 if(-not $coldResult.ok){throw "Cold start falhou: $($coldResult.error)"}
 $main=Wait-Window $title
 $dialog=Wait-Window $dialogTitle
 if((Get-Field $dialog 301) -ne $coldUrl){throw 'Cold start perdeu URL'}
 [void][FdmWin]::SendMessage($dialog,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
 [void][FdmWin]::SendMessage($main,0x111,[IntPtr]199,[IntPtr]::Zero)
 Start-Sleep -Milliseconds 600
 Write-Output 'PASS: handshake, bloqueio file:, IPC app aberto, recusa ocupado, cold start e URL/destino'
} finally {
 if($gui -and -not $gui.HasExited){$gui.Kill()}
 foreach($p in @(Get-Process -Name 'fluxodm' -ErrorAction SilentlyContinue)) {
   if($p.Path -eq $app) {if(-not $p.HasExited){$p.Kill()}}
 }
}

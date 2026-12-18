param([string]$RunName='baseline',[string]$CaptureSubdir='')
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.Encoding]::UTF8
$root=Split-Path (Split-Path $PSScriptRoot)
$exe=Join-Path $root 'target\dpi-fix-v012\release\fluxodm.exe'
if(-not(Test-Path $exe)){throw "Executavel isolado ausente: $exe"}
if(Get-Process fluxodm -ErrorAction SilentlyContinue){throw 'Feche o FluxoDM antes do diagnostico.'}
$run=Join-Path $root "target\dpi-fix-v012\$RunName"
$sandbox=Join-Path $root ('target\dpi-fix-v012\sandbox-dpi-'+[guid]::NewGuid().ToString('N'))
$shots=if($CaptureSubdir){Join-Path $root "target\dpi-fix-v012\captures\$CaptureSubdir"}else{Join-Path $root 'target\dpi-fix-v012\captures\baseline'}
New-Item -ItemType Directory -Force $run,"$sandbox\Downloads","$sandbox\AppData",$shots | Out-Null
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;using System.Text;using System.Collections.Generic;using System.Runtime.InteropServices;
public static class DpiProbe{
 [StructLayout(LayoutKind.Sequential)] public struct R{public int l,t,r,b;}
 [StructLayout(LayoutKind.Sequential)] public struct P{public UIntPtr id;public uint bytes;public IntPtr data;}
 [StructLayout(LayoutKind.Sequential)] public struct MI{public int size;public R mon,work;public int flags;}
 public delegate bool E(IntPtr h,IntPtr l);
 [DllImport("user32.dll")]public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);
 [DllImport("user32.dll")]public static extern bool EnumWindows(E e,IntPtr l);
 [DllImport("user32.dll")]public static extern bool EnumChildWindows(IntPtr h,E e,IntPtr l);
 [DllImport("user32.dll")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern int GetClassNameW(IntPtr h,StringBuilder s,int n);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern int GetWindowTextW(IntPtr h,StringBuilder s,int n);
 [DllImport("user32.dll")]public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll")]public static extern int GetDlgCtrlID(IntPtr h);
 [DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);
 [DllImport("user32.dll")]public static extern bool GetClientRect(IntPtr h,out R r);
 [DllImport("user32.dll")]public static extern bool MapWindowPoints(IntPtr f,IntPtr t,ref R r,int n);
 [DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")]public static extern bool IsWindowEnabled(IntPtr h);
 [DllImport("user32.dll")]public static extern IntPtr GetParent(IntPtr h);
 [DllImport("user32.dll")]public static extern uint GetDpiForWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern IntPtr MonitorFromWindow(IntPtr h,uint f);
 [DllImport("user32.dll")]public static extern bool GetMonitorInfo(IntPtr m,ref MI i);
 [DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")]public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageW")]public static extern IntPtr SendText(IntPtr h,uint m,IntPtr w,StringBuilder s);
 [DllImport("user32.dll",EntryPoint="SendMessageTimeoutW")]public static extern IntPtr DeliverTimeout(IntPtr h,uint m,IntPtr w,ref P p,uint flags,uint timeout,out UIntPtr result);
 [DllImport("user32.dll")]public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint f);
 [DllImport("dwmapi.dll")]public static extern int DwmGetWindowAttribute(IntPtr h,int a,out R r,int n);
 [DllImport("user32.dll")]public static extern IntPtr GetDC(IntPtr h);
 [DllImport("user32.dll")]public static extern int ReleaseDC(IntPtr h,IntPtr dc);
 [DllImport("gdi32.dll")]public static extern IntPtr SelectObject(IntPtr dc,IntPtr o);
 [DllImport("gdi32.dll")]public static extern IntPtr DeleteObject(IntPtr o);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern int DrawTextW(IntPtr dc,string s,int n,ref R r,uint f);
 public static IntPtr FindByControl(uint pid,int id,bool requireVisible){IntPtr found=IntPtr.Zero;EnumWindows(delegate(IntPtr h,IntPtr l){uint p;GetWindowThreadProcessId(h,out p);if(p!=pid)return true;var c=new StringBuilder(64);GetClassNameW(h,c,64);if(c.ToString()!="FluxoDM.Native")return true;if(requireVisible&&!IsWindowVisible(h))return true;if(GetDlgItem(h,id)==IntPtr.Zero)return true;found=h;return false;},IntPtr.Zero);return found;}
 public static bool Deliver(IntPtr h,string json){IntPtr s=Marshal.StringToHGlobalUni(json);try{P p=new P();p.id=(UIntPtr)0xF108;p.bytes=(uint)((json.Length+1)*2);p.data=s;UIntPtr result;DeliverTimeout(h,0x4a,IntPtr.Zero,ref p,2,3000,out result);return result.ToUInt64()==0xF107;}finally{Marshal.FreeHGlobal(s);}}
 static string Class(IntPtr h){var b=new StringBuilder(128);GetClassNameW(h,b,b.Capacity);return b.ToString();}
 static string Text(IntPtr h){var b=new StringBuilder(4096);GetWindowTextW(h,b,b.Capacity);return b.ToString().Replace("\r"," ").Replace("\n"," ").Replace("\t"," ");}
 static bool Clipped(IntPtr h,string cls,int cw,int ch){
  if(cls!="Button"&&cls!="Static")return false;string text=Text(h);if(text.Length==0)return false;
  IntPtr dc=GetDC(h);IntPtr font=SendMessage(h,0x31,IntPtr.Zero,IntPtr.Zero);IntPtr old=font==IntPtr.Zero?IntPtr.Zero:SelectObject(dc,font);
  try{if(cls=="Button"){R r=new R();r.l=0;r.t=0;r.r=0;r.b=0;DrawTextW(dc,text,-1,ref r,0xC20);return r.r>cw-2||r.b>ch+1;}else{R r=new R();r.l=0;r.t=0;r.r=Math.Max(1,cw-4);r.b=0;DrawTextW(dc,text,-1,ref r,0xC10);return r.b>ch+2;}}
  finally{if(old!=IntPtr.Zero)SelectObject(dc,old);ReleaseDC(h,dc);}
 }
 public static string Inspect(IntPtr h){
  var o=new StringBuilder();R wr,cr,fr;GetWindowRect(h,out wr);GetClientRect(h,out cr);bool hasFrame=DwmGetWindowAttribute(h,9,out fr,16)==0;if(!hasFrame)fr=wr;
  MI mi=new MI();mi.size=Marshal.SizeOf(typeof(MI));GetMonitorInfo(MonitorFromWindow(h,2),ref mi);uint dpi=GetDpiForWindow(h);
  int outL=Math.Max(0,mi.work.l-fr.l),outT=Math.Max(0,mi.work.t-fr.t),outR=Math.Max(0,fr.r-mi.work.r),outB=Math.Max(0,fr.b-mi.work.b);bool outWork=outL+outT+outR+outB>0;
  var kids=new List<IntPtr>();EnumChildWindows(h,delegate(IntPtr k,IntPtr l){if(GetParent(k)==h&&IsWindowVisible(k))kids.Add(k);return true;},IntPtr.Zero);
  int outside=0,zero=0,clip=0,overlap=0;var rects=new List<R>();var desc=new List<string>();
  o.AppendLine("SUMMARY\tdpi="+dpi+"\traw="+wr.l+","+wr.t+","+wr.r+","+wr.b+"\tframe="+fr.l+","+fr.t+","+fr.r+","+fr.b+"\twork="+mi.work.l+","+mi.work.t+","+mi.work.r+","+mi.work.b+"\tclient="+cr.r+"x"+cr.b+"\toutWork="+(outWork?1:0)+"\toutWorkPx="+outL+","+outT+","+outR+","+outB+"\tcontrols="+kids.Count);
  foreach(IntPtr k in kids){R r;GetWindowRect(k,out r);MapWindowPoints(IntPtr.Zero,h,ref r,2);int cw=r.r-r.l,ch=r.b-r.t;bool bad=r.l<0||r.t<0||r.r>cr.r||r.b>cr.b;bool z=cw<=0||ch<=0;if(bad)outside++;if(z)zero++;string cls=Class(k);bool cl=Clipped(k,cls,cw,ch);if(cl)clip++;rects.Add(r);desc.Add("id="+GetDlgCtrlID(k)+" class="+cls+" ["+r.l+","+r.t+","+r.r+","+r.b+"]");
   o.AppendLine("CTRL\tid="+GetDlgCtrlID(k)+"\tclass="+cls+"\trect="+r.l+","+r.t+","+r.r+","+r.b+"\tenabled="+(IsWindowEnabled(k)?1:0)+"\toutside="+(bad?1:0)+"\tzero="+(z?1:0)+"\tclip="+(cl?1:0)+"\ttext="+Text(k));}
  for(int a=0;a<rects.Count;a++)for(int b=a+1;b<rects.Count;b++){R x=rects[a],y=rects[b];int iw=Math.Min(x.r,y.r)-Math.Max(x.l,y.l),ih=Math.Min(x.b,y.b)-Math.Max(x.t,y.t);if(iw>2&&ih>2){overlap++;o.AppendLine("OVERLAP\t"+desc[a]+" X "+desc[b]+"\t"+iw+"x"+ih);}}
  o.AppendLine("FLAGS\toutWork="+(outWork?1:0)+"\toutsideControls="+outside+"\tzeroControls="+zero+"\tclippedText="+clip+"\toverlappingPairs="+overlap);
  return o.ToString();
 }
}
'@
[void][DpiProbe]::SetProcessDpiAwarenessContext([IntPtr](-4))
$log=New-Object Collections.Generic.List[string]
function Log([string]$s){$script:log.Add($s);Write-Output $s}
function Shot([IntPtr]$h,[string]$name){
 $r=New-Object DpiProbe+R;[void][DpiProbe]::GetWindowRect($h,[ref]$r)
 $width=[int]($r.r-$r.l);$height=[int]($r.b-$r.t)
 if($width -lt 1 -or $height -lt 1){Write-Warning "Captura ignorada para ${name}: retângulo inválido ${width}x${height}.";return}
 $b=[Drawing.Bitmap]::new($width,$height);$g=[Drawing.Graphics]::FromImage($b);$dc=$g.GetHdc();[void][DpiProbe]::PrintWindow($h,$dc,2);$g.ReleaseHdc($dc);$g.Dispose()
 $b.Save((Join-Path $shots "$name.png"));$b.Dispose()
}
function MeasureWindow([string]$name,[IntPtr]$h){
 $text=[DpiProbe]::Inspect($h);$lines=$text.TrimEnd().Split("`n")
 $summary=(($lines|Where-Object{$_ -like 'SUMMARY*'}) -replace '^SUMMARY\t','' )
 $flags=(($lines|Where-Object{$_ -like 'FLAGS*'}) -replace '^FLAGS\t','' )
 Log "[$name] $summary $flags"
 foreach($l in $lines){if($l -notlike 'SUMMARY*'){Log "[$name] $l"}}
 Shot $h $name
}
function WaitWin([uint32]$processId,[int]$id,[int]$seconds=12,$visible=$true){
 $end=[DateTime]::UtcNow.AddSeconds($seconds);do{$h=[DpiProbe]::FindByControl($processId,$id,$visible);if($h -ne [IntPtr]::Zero){return $h};Start-Sleep -Milliseconds 120}while([DateTime]::UtcNow -lt $end)
 throw "Janela ausente (controle $id)"
}
function WaitGone([int]$id,[int]$seconds=5){$end=[DateTime]::UtcNow.AddSeconds($seconds);do{if([DpiProbe]::FindByControl([uint32]$app.Id,$id,$true) -eq [IntPtr]::Zero){return};Start-Sleep -Milliseconds 100}while([DateTime]::UtcNow -lt $end);throw "Janela continua visivel (controle $id)"}
function Cmd([IntPtr]$h,[int]$id){if(-not[DpiProbe]::PostMessage($h,0x111,[IntPtr]$id,[IntPtr]::Zero)){throw "PostMessage falhou: $id"};Start-Sleep -Milliseconds 350}
function OpenClose([string]$name,[IntPtr]$main,[int]$open,[int]$marker,[int]$close,[int]$shotMs=450){
 Cmd $main $open;$h=WaitWin ([uint32]$app.Id) $marker;Start-Sleep -Milliseconds $shotMs;MeasureWindow $name $h;Cmd $h $close;WaitGone $marker
}
$app=$null;$server=$null;$oldProfile=$env:USERPROFILE;$oldLocal=$env:LOCALAPPDATA
try{
 $portfile=Join-Path $sandbox 'port.txt'
 $server=Start-Process node -ArgumentList @(('"'+(Join-Path $PSScriptRoot 'fixture-chat-review.cjs')+'"'),('"'+$portfile+'"')) -PassThru -WindowStyle Hidden
 $until=[DateTime]::UtcNow.AddSeconds(8);while(!(Test-Path $portfile)){if([DateTime]::UtcNow -gt $until){throw 'Servidor local nao iniciou'};Start-Sleep -Milliseconds 100}
 $port=Get-Content $portfile
 $env:USERPROFILE=$sandbox;$env:LOCALAPPDATA="$sandbox\AppData"
 $app=Start-Process $exe -PassThru
 $env:USERPROFILE=$oldProfile;$env:LOCALAPPDATA=$oldLocal
 $main=WaitWin ([uint32]$app.Id) 12 15
 Start-Sleep -Milliseconds 800
 MeasureWindow 'principal' $main

 $json=@{url="http://127.0.0.1:$port/opaque";filename='dpi-baseline.zip'}|ConvertTo-Json -Compress
 if(-not[DpiProbe]::Deliver($main,$json)){throw 'IPC de confirmacao falhou'}
 $d=WaitWin ([uint32]$app.Id) 303;Start-Sleep -Milliseconds 500;MeasureWindow 'confirmacao' $d;[void][DpiProbe]::PostMessage($d,0x10,[IntPtr]::Zero,[IntPtr]::Zero);WaitGone 303

 OpenClose 'opcoes' $main 106 531 536
 OpenClose 'agendador' $main 107 632 607
 OpenClose 'colunas' $main 669 918 919
 OpenClose 'localizar' $main 172 800 801
 OpenClose 'limitador' $main 182 814 815
 OpenClose 'sobre' $main 130 926 926
 OpenClose 'apoio' $main 112 1420 1420

 Cmd $main 1300;$h=WaitWin ([uint32]$app.Id) 907;Start-Sleep -Milliseconds 500;MeasureWindow 'ajuda' $h
 [void][DpiProbe]::PostMessage($h,0x10,[IntPtr]::Zero,[IntPtr]::Zero);WaitGone 907

 $json=@{url="http://127.0.0.1:$port/slow";filename='progresso-dpi.exe'}|ConvertTo-Json -Compress
 if(-not[DpiProbe]::Deliver($main,$json)){throw 'IPC slow falhou'}
 $d=WaitWin ([uint32]$app.Id) 303;Start-Sleep -Milliseconds 300;Cmd $d 312;WaitGone 303
 $p=WaitWin ([uint32]$app.Id) 226 12;Start-Sleep -Milliseconds 500;MeasureWindow 'progresso-detalhes' $p
 Cmd $p 230;Start-Sleep -Milliseconds 500;MeasureWindow 'progresso-resumo' $p
 $visibleProgress=[DpiProbe]::FindByControl([uint32]$app.Id,226,$true);if($visibleProgress -ne [IntPtr]::Zero){[void][DpiProbe]::PostMessage($visibleProgress,0x10,[IntPtr]::Zero,[IntPtr]::Zero);WaitGone 226}

 Cmd $main 104;$del=WaitWin ([uint32]$app.Id) 1801;Start-Sleep -Milliseconds 500;MeasureWindow 'confirmar-exclusao' $del;Cmd $del 1804;WaitGone 1801

 $json=@{url="http://127.0.0.1:$port/fast";filename='conclusao-dpi.zip'}|ConvertTo-Json -Compress
 if(-not[DpiProbe]::Deliver($main,$json)){throw 'IPC fast falhou'}
 $d=WaitWin ([uint32]$app.Id) 303;Start-Sleep -Milliseconds 300;Cmd $d 312
 $c=WaitWin ([uint32]$app.Id) 404 15;Start-Sleep -Milliseconds 500;MeasureWindow 'conclusao' $c;Cmd $c 413;WaitGone 404

 Log 'DPI_BASELINE=OK'
}finally{
 $env:USERPROFILE=$oldProfile;$env:LOCALAPPDATA=$oldLocal
 try{$lines=$script:log;Set-Content -LiteralPath (Join-Path $run 'inspect.txt') -Value $lines -Encoding UTF8}catch{}
 if($app -and -not $app.HasExited){$m=[DpiProbe]::FindByControl([uint32]$app.Id,12,$false);if($m -ne [IntPtr]::Zero){[void][DpiProbe]::PostMessage($m,0x111,[IntPtr]199,[IntPtr]::Zero)};if(-not $app.WaitForExit(12000)){Stop-Process -Id $app.Id -Force}}
 if($server -and -not $server.HasExited){Stop-Process -Id $server.Id -Force}
}

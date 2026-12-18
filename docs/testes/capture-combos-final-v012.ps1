$ErrorActionPreference='Stop'
$root=Split-Path (Split-Path $PSScriptRoot)
if(Get-Process fluxodm -ErrorAction SilentlyContinue){throw 'Feche o FluxoDM antes da captura.'}
$out=Join-Path $root 'target\dpi-fix-v012\captures\theme-final';New-Item -ItemType Directory -Force $out|Out-Null
$sb=Join-Path $root ('target\capture-'+[guid]::NewGuid().ToString('N'));New-Item -ItemType Directory -Force "$sb\Downloads","$sb\AppData"|Out-Null
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;using System.Text;using System.Collections.Generic;using System.Runtime.InteropServices;
public static class S{
 [StructLayout(LayoutKind.Sequential)] public struct R{public int l,t,r,b;}
 [StructLayout(LayoutKind.Sequential)] public struct P{public UIntPtr id;public uint n;public IntPtr d;}
 [StructLayout(LayoutKind.Sequential)] public struct CB{public int size;public R item,button;public int state;public IntPtr combo,edit,list;}
 [StructLayout(LayoutKind.Sequential)] public struct MI{public int size;public R mon,work;public int flags;}
 public delegate bool E(IntPtr h,IntPtr l);
 [DllImport("user32.dll")]public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);
 [DllImport("user32.dll")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
 [DllImport("user32.dll")]public static extern IntPtr GetDlgItem(IntPtr h,int i);
 [DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);
 [DllImport("user32.dll")]public static extern bool GetClientRect(IntPtr h,out R r);
 [DllImport("user32.dll")]public static extern int MapWindowPoints(IntPtr f,IntPtr t,ref R r,int n);
 [DllImport("user32.dll")]public static extern bool EnumChildWindows(IntPtr h,E e,IntPtr l);
 [DllImport("user32.dll")]public static extern IntPtr GetParent(IntPtr h);
 [DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")]public static extern uint GetDpiForWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern IntPtr MonitorFromWindow(IntPtr h,uint f);
 [DllImport("user32.dll")]public static extern bool GetMonitorInfo(IntPtr m,ref MI i);
 [DllImport("user32.dll")]public static extern bool GetComboBoxInfo(IntPtr h,ref CB i);
 [DllImport("user32.dll")]public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint f);
 [DllImport("dwmapi.dll")]public static extern int DwmGetWindowAttribute(IntPtr h,int a,out R r,int n);
 [DllImport("user32.dll")]public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll",EntryPoint="SendMessageW")]public static extern IntPtr Copy(IntPtr h,uint m,IntPtr w,ref P p);
 public static IntPtr Find(uint pid,int id){IntPtr h=IntPtr.Zero;while((h=FindWindowEx(IntPtr.Zero,h,"FluxoDM.Native",null))!=IntPtr.Zero){uint p;GetWindowThreadProcessId(h,out p);if(p==pid&&GetDlgItem(h,id)!=IntPtr.Zero)return h;}return IntPtr.Zero;}
 public static string Outside(IntPtr h){R c;GetClientRect(h,out c);int mx=0,my=0,bad=0,n=0;EnumChildWindows(h,delegate(IntPtr k,IntPtr l){if(GetParent(k)!=h||!IsWindowVisible(k))return true;R r;GetWindowRect(k,out r);MapWindowPoints(IntPtr.Zero,h,ref r,2);n++;mx=Math.Max(mx,r.r);my=Math.Max(my,r.b);if(r.l<0||r.t<0||r.r>c.r)bad++;else if(r.b>c.b&&(r.b-r.t)<100)bad++;return true;},IntPtr.Zero);return "cliente="+c.r+"x"+c.b+" controles="+n+" maxDireita="+mx+" maxBase="+my+" fora="+bad;}
}
'@
[void][S]::SetProcessDpiAwarenessContext([IntPtr](-4))
function Shot($h,$name,[switch]$frame){$r=New-Object S+R;[void][S]::GetWindowRect($h,[ref]$r);$b=New-Object Drawing.Bitmap ($r.r-$r.l),($r.b-$r.t);$g=[Drawing.Graphics]::FromImage($b);$d=$g.GetHdc();[void][S]::PrintWindow($h,$d,2);$g.ReleaseHdc($d);$g.Dispose()
 if($frame){$v=New-Object S+R;[void][S]::DwmGetWindowAttribute($h,9,[ref]$v,16);$c=$b.Clone((New-Object Drawing.Rectangle ($v.l-$r.l),($v.t-$r.t),($v.r-$v.l),($v.b-$v.t)),$b.PixelFormat);$b.Dispose();$b=$c}
 $b.Save((Join-Path $out "$name.png"));$b.Dispose()}
function Report($h,$name){$m=New-Object S+MI;$m.size=40;[void][S]::GetMonitorInfo([S]::MonitorFromWindow($h,2),[ref]$m);$r=New-Object S+R;[void][S]::GetWindowRect($h,[ref]$r)
 "$name dpi=$([S]::GetDpiForWindow($h)) janela=$($r.l),$($r.t),$($r.r),$($r.b) areaUtil=$($m.work.r-$m.work.l)x$($m.work.b-$m.work.t) $([S]::Outside($h))"}
function Lists($h,$ids,$prefix){foreach($id in $ids){$c=[S]::GetDlgItem($h,$id);$i=New-Object S+CB;$i.size=[Runtime.InteropServices.Marshal]::SizeOf($i);[void][S]::SendMessage($c,0x14f,[IntPtr]1,[IntPtr]::Zero);Start-Sleep -Milliseconds 700;[void][S]::GetComboBoxInfo($c,[ref]$i);Shot $i.list "$prefix-lista$id";[void][S]::SendMessage($c,0x14f,[IntPtr]::Zero,[IntPtr]::Zero)}}
function Cmd($h,$id){[void][S]::PostMessage($h,0x111,[IntPtr]$id,[IntPtr]::Zero);Start-Sleep -Milliseconds 1200}
$op=$env:USERPROFILE;$ol=$env:LOCALAPPDATA;$env:USERPROFILE=$sb;$env:LOCALAPPDATA="$sb\AppData"
$app=Start-Process "$root\target\dpi-fix-v012\release\fluxodm.exe" -ArgumentList '--host-spawn' -PassThru
$env:USERPROFILE=$op;$env:LOCALAPPDATA=$ol
try{
 Start-Sleep 2
 $main=[IntPtr]::Zero;$x=[IntPtr]::Zero;while(($x=[S]::FindWindowEx([IntPtr]::Zero,$x,'FluxoDM.Native','Flux Download Manager v0.1.2')) -ne [IntPtr]::Zero){$p=0;[void][S]::GetWindowThreadProcessId($x,[ref]$p);if($p -eq $app.Id){$main=$x}}
 if($main -eq [IntPtr]::Zero){throw 'janela principal nao encontrada'}
 foreach($tema in 'escuro','claro'){
  $json='{"url":"http://127.0.0.1:9/x","filename":"teste.zip"}'
  $p=New-Object S+P;$p.id=[UIntPtr][uint64]0xF108;$p.n=($json.Length+1)*2;$p.d=[Runtime.InteropServices.Marshal]::StringToHGlobalUni($json)
  [void][S]::Copy($main,0x4a,[IntPtr]::Zero,[ref]$p);Start-Sleep 2
  $h=[S]::Find($app.Id,303);Report $h "confirmacao-$tema";Shot $h "confirmacao-$tema" -frame;Lists $h @(303,315,316) "confirmacao-$tema";Cmd $h 313;$w=[S]::Find($app.Id,1820);Start-Sleep -Milliseconds 300;if($w -ne [IntPtr]::Zero){Cmd $w 1826}
  Cmd $main 106;$h=[S]::Find($app.Id,531);Report $h "opcoes-$tema";Shot $h "opcoes-$tema" -frame;Lists $h @(531) "opcoes-$tema";Cmd $h 536
  Cmd $main 107;$h=[S]::Find($app.Id,632);Report $h "agendador-$tema";Shot $h "agendador-$tema" -frame;Lists $h @(632,623) "agendador-$tema";Cmd $h 607
  Cmd $main 664
 }
 'CAPTURAS=OK'
}finally{Stop-Process -Id $app.Id -Force}

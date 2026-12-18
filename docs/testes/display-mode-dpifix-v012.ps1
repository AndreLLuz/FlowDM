if(-not('DisplayModeV012' -as [type])){
Add-Type @'
using System;using System.Runtime.InteropServices;using System.Collections.Generic;
public static class DisplayModeV012{
 [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] public struct DEVMODE{
  [MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)] public string dmDeviceName;public short dmSpecVersion,dmDriverVersion,dmSize,dmDriverExtra;public int dmFields;
  public int dmPositionX,dmPositionY,dmDisplayOrientation,dmDisplayFixedOutput;public short dmColor,dmDuplex,dmYResolution,dmTTOption,dmCollate;
  [MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)] public string dmFormName;public short dmLogPixels;public int dmBitsPerPel,dmPelsWidth,dmPelsHeight,dmDisplayFlags,dmDisplayFrequency,dmICMMethod,dmICMIntent,dmMediaType,dmDitherType,dmReserved1,dmReserved2,dmPanningWidth,dmPanningHeight;}
 [Serializable] public class DisplayInfo{public int Width,Height,RefreshRate,BitsPerPixel,PositionX,PositionY,Orientation;public string Text(){return Width+"x"+Height+"@"+RefreshRate+"Hz bpp="+BitsPerPixel+" pos="+PositionX+","+PositionY+" orient="+Orientation;}}
 [StructLayout(LayoutKind.Sequential)] struct POINT{public int X,Y;}
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string d,int i,ref DEVMODE m);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string d,ref DEVMODE m,IntPtr h,uint f,IntPtr p);
 [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr c);
 [DllImport("user32.dll")] static extern IntPtr MonitorFromPoint(POINT p,uint f);
 [DllImport("shcore.dll")] static extern int GetDpiForMonitor(IntPtr m,int t,out uint x,out uint y);
 public static int MonitorDpi(){SetProcessDpiAwarenessContext(new IntPtr(-4));POINT p;p.X=0;p.Y=0;IntPtr m=MonitorFromPoint(p,1);uint x=0,y=0;if(GetDpiForMonitor(m,0,out x,out y)!=0)return 0;return (int)x;}
 [DllImport("user32.dll")] static extern int GetDisplayConfigBufferSizes(uint flags,out uint numPath,out uint numMode);
 [DllImport("user32.dll")] static extern int QueryDisplayConfig(uint flags,ref uint numPath,IntPtr paths,ref uint numMode,IntPtr modes,IntPtr topologyId);
 [DllImport("user32.dll")] static extern int DisplayConfigGetDeviceInfo(IntPtr packet);
 [DllImport("user32.dll")] static extern int DisplayConfigSetDeviceInfo(IntPtr packet);
 public static long[] ActiveSource(){
  uint np=0,nm=0;if(GetDisplayConfigBufferSizes(2,out np,out nm)!=0||np==0)return null;
  IntPtr p=Marshal.AllocHGlobal((int)np*72),m=Marshal.AllocHGlobal((int)Math.Max(nm,1)*128);
  try{uint rp=np,rm=nm;if(QueryDisplayConfig(2,ref rp,p,ref rm,m,IntPtr.Zero)!=0||rp==0)return null;
   long lo=Marshal.ReadInt32(p,0);long hi=Marshal.ReadInt32(p,4);long id=(uint)Marshal.ReadInt32(p,8);
   return new long[]{lo,hi,id};}finally{Marshal.FreeHGlobal(p);Marshal.FreeHGlobal(m);}
 }
 public static int[] GetDpiScale(long lo,long hi,long id){
  IntPtr b=Marshal.AllocHGlobal(32);try{for(int i=0;i<32;i++)Marshal.WriteByte(b,i,0);
   Marshal.WriteInt32(b,0,-3);Marshal.WriteInt32(b,4,32);Marshal.WriteInt32(b,8,(int)lo);Marshal.WriteInt32(b,12,(int)hi);Marshal.WriteInt32(b,16,(int)id);
   int r=DisplayConfigGetDeviceInfo(b);if(r!=0)return null;
   return new int[]{r,Marshal.ReadInt32(b,20),Marshal.ReadInt32(b,24),Marshal.ReadInt32(b,28)};}finally{Marshal.FreeHGlobal(b);}
 }
 public static int SetDpiScale(long lo,long hi,long id,int rel){
  IntPtr b=Marshal.AllocHGlobal(24);try{for(int i=0;i<24;i++)Marshal.WriteByte(b,i,0);
   Marshal.WriteInt32(b,0,-4);Marshal.WriteInt32(b,4,24);Marshal.WriteInt32(b,8,(int)lo);Marshal.WriteInt32(b,12,(int)hi);Marshal.WriteInt32(b,16,(int)id);Marshal.WriteInt32(b,20,rel);
   return DisplayConfigSetDeviceInfo(b);}finally{Marshal.FreeHGlobal(b);}
 }
 public static DisplayInfo Current(){DEVMODE m=new DEVMODE();m.dmSize=(short)Marshal.SizeOf(typeof(DEVMODE));if(!EnumDisplaySettingsW(null,-1,ref m))return null;return Info(m);}
 static DisplayInfo Info(DEVMODE m){DisplayInfo i=new DisplayInfo();i.Width=m.dmPelsWidth;i.Height=m.dmPelsHeight;i.RefreshRate=m.dmDisplayFrequency;i.BitsPerPixel=m.dmBitsPerPel;i.PositionX=m.dmPositionX;i.PositionY=m.dmPositionY;i.Orientation=m.dmDisplayOrientation;return i;}
 public static string Supported(int w,int h){var s=new SortedSet<int>();DEVMODE m=new DEVMODE();m.dmSize=(short)Marshal.SizeOf(typeof(DEVMODE));int i=0;while(EnumDisplaySettingsW(null,i++,ref m)){if(m.dmPelsWidth==w&&m.dmPelsHeight==h&&m.dmBitsPerPel==32)s.Add(m.dmDisplayFrequency);}return string.Join(",",s);}
 public static string[] AllModes(){var s=new SortedDictionary<string,SortedSet<int>>();DEVMODE m=new DEVMODE();m.dmSize=(short)Marshal.SizeOf(typeof(DEVMODE));int i=0;while(EnumDisplaySettingsW(null,i++,ref m)){if(m.dmBitsPerPel!=32)continue;string k=m.dmPelsWidth+"x"+m.dmPelsHeight;if(!s.ContainsKey(k))s.Add(k,new SortedSet<int>());s[k].Add(m.dmDisplayFrequency);}var o=new List<string>();foreach(var kv in s)o.Add(kv.Key+":"+string.Join(",",kv.Value));return o.ToArray();}
 public static int Apply(int w,int h,int hz,int bpp){DEVMODE m=new DEVMODE();m.dmSize=(short)Marshal.SizeOf(typeof(DEVMODE));int i=0;while(EnumDisplaySettingsW(null,i++,ref m)){if(m.dmPelsWidth==w&&m.dmPelsHeight==h&&m.dmDisplayFrequency==hz&&m.dmBitsPerPel==bpp){m.dmFields=0x00040000|0x00080000|0x00100000|0x00400000;return ChangeDisplaySettingsExW(null,ref m,IntPtr.Zero,0,IntPtr.Zero);}}return -99;}
}
'@
}
function Get-CurrentDisplayMode { $m=[DisplayModeV012]::Current(); if($null -eq $m){throw 'Nao foi possivel ler o modo de exibicao atual.'}; return $m }
function Get-MonitorDpi { return [DisplayModeV012]::MonitorDpi() }
$script:DpiVals=@(100,125,150,175,200,225,250,300,350,400,450,500)
function Get-DpiScaleInfo {
 $s=[DisplayModeV012]::ActiveSource(); if($null -eq $s){throw 'Nao foi possivel localizar a fonte de exibicao ativa.'}
 $r=[DisplayModeV012]::GetDpiScale($s[0],$s[1],$s[2])
 if($null -eq $r){throw 'DisplayConfigGetDeviceInfo(GET_DPI_SCALE) falhou.'}
 $min=$r[1];$cur=$r[2];$max=$r[3];$mi=-$min
 $curPct=$script:DpiVals[$mi+$cur];$recPct=$script:DpiVals[$mi];$minPct=$script:DpiVals[$mi+$min];$maxPct=$script:DpiVals[$mi+$max]
 return [pscustomobject]@{Source=$s;MinRel=$min;CurRel=$cur;MaxRel=$max;CurrentPercent=$curPct;RecommendedPercent=$recPct;MinPercent=$minPct;MaxPercent=$maxPct}
}
function Set-DpiScalePercent([int]$percent,[int]$attempts=4){
 $base=Get-DpiScaleInfo
 $idx=-1;$recIdx=-1
 for($i=0;$i -lt $script:DpiVals.Count;$i++){ if($script:DpiVals[$i] -eq $percent){$idx=$i}; if($script:DpiVals[$i] -eq $base.RecommendedPercent){$recIdx=$i} }
 if($idx -lt 0 -or $recIdx -lt 0){throw "Escala $percent% nao suportada na tabela do sistema."}
 $rel=$idx-$recIdx
 if($rel -lt $base.MinRel -or $rel -gt $base.MaxRel){throw "Escala $percent% fora do intervalo suportado (rel=$rel, min=$($base.MinRel), max=$($base.MaxRel))."}
 $expectedDpi=[int]($percent*96/100)
 for($i=1;$i -le $attempts;$i++){
  $code=[DisplayModeV012]::SetDpiScale($base.Source[0],$base.Source[1],$base.Source[2],$rel)
  Start-Sleep -Milliseconds 900
  $now=Get-DpiScaleInfo; $dpi=Get-MonitorDpi
  if($code -eq 0 -and $now.CurrentPercent -eq $percent -and $dpi -eq $expectedDpi){return [pscustomobject]@{Percent=$now.CurrentPercent;Dpi=$dpi;RecommendedPercent=$now.RecommendedPercent;CurRel=$now.CurRel}}
 }
 throw "Falha ao aplicar escala ${percent}% (codigo $code; atual $($now.CurrentPercent)%, dpi=$dpi)."
}
function Test-SameDisplayMode($a,$b){ return $a -and $b -and $a.Width -eq $b.Width -and $a.Height -eq $b.Height -and $a.RefreshRate -eq $b.RefreshRate -and $a.BitsPerPixel -eq $b.BitsPerPixel }
function Set-DisplayModeVerified($target,[int]$attempts=3){
 $last=$null
 for($i=1;$i -le $attempts;$i++){
  $code=[DisplayModeV012]::Apply([int]$target.Width,[int]$target.Height,[int]$target.RefreshRate,[int]$target.BitsPerPixel)
  Start-Sleep -Milliseconds 900
  $last=Get-CurrentDisplayMode
  if($code -eq 0 -and (Test-SameDisplayMode $last $target)){return $last}
 }
 throw "Falha ao aplicar modo $($target.Width)x$($target.Height)@$($target.RefreshRate)Hz (codigo $code; atual $($last.Text()))."
}

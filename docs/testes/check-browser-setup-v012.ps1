# Compile the production helper with ONLY its registry root redirected to a disposable test key.
$ErrorActionPreference='Stop'
$root=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$box=Join-Path $root ('target\v012-browser-setup-'+[Guid]::NewGuid().ToString('N'))
Copy-Item (Join-Path $root 'target\dpi-fix-v012\package\stage-final-20261218') $box -Recurse
$source=[IO.File]::ReadAllText((Join-Path $root 'packaging\BrowserSetup.cs'))
$key='Software\FluxoDM-Setup-Test-'+[Guid]::NewGuid().ToString('N')
$source=$source.Replace('@"Software\"','@"'+$key+'\"')
if($source -notmatch 'FluxoDM-Setup-Test-'){throw 'Registry test redirection failed'}
# Application base directory in the test harness is PowerShell; point only test Root at sandbox.
$source=$source.Replace('AppDomain.CurrentDomain.BaseDirectory','@"'+$box+'"')
$cs=Join-Path $box 'TestSetup.cs'
[IO.File]::WriteAllText($cs,$source,[Text.UTF8Encoding]::new($true))
$csc=Join-Path $env:windir 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$dll=Join-Path $box 'TestSetup.dll'
& $csc /nologo /codepage:65001 /target:library /reference:System.Web.Extensions.dll "/out:$dll" $cs
if($LASTEXITCODE -ne 0){throw 'Helper test compile failed'}
$type=[Reflection.Assembly]::LoadFile($dll).GetType('BrowserSetup')
$flags=[Reflection.BindingFlags]'NonPublic,Static'
function Call([string]$name,[int]$i){return $type.GetMethod($name,$flags).Invoke($null,@($i))}
try {
 foreach($i in @(0)){
  Call 'Enable' $i
  if(!(Call 'Owned' $i)){throw 'Registration ownership failed'}
  $manifest=Get-Content (Join-Path $box 'native-host.json') -Raw | ConvertFrom-Json
  if($manifest.path -ne (Join-Path $box 'fluxodm-native-host.exe')){throw 'Wrong native host path'}
  if($manifest.allowed_origins[0] -ne 'chrome-extension://hoijmklneijgogldgnhekipgponlhpph/'){throw 'Wrong origin'}
  Call 'Disable' $i
  if(Call 'Owned' $i){throw 'Unregister failed'}
 }
 Write-Output 'BROWSER_SETUP_REGISTER_UNREGISTER_BRAVE=PASS isolated registry root'
} finally {
 if(Test-Path ('HKCU:\'+$key)){Remove-Item ('HKCU:\'+$key) -Recurse -Force}
}

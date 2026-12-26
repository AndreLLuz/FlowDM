; ID da Chrome Web Store: preencher apos a publicacao. Vazio desativa o registro.
#define FlowExtensionId ""
#define FlowExtensionUpdateUrl "https://clients2.google.com/service/update2/crx"
; Instalador 0.1.8: Brave/Chrome compartilham o registro; Edge e separado.
#define AppVersion "0.1.8"
[Setup]
AppId={{B8F5E58A-64C2-47C8-9E17-417119C1A711}
AppName=FlowDM
AppVersion={#AppVersion}
AppPublisher=Andre Luz
DefaultDirName={autopf}\FluxoDM
DefaultGroupName=FlowDM
OutputDir=..\target\flowdm-v018\package
OutputBaseFilename=FlowDM-Setup-{#AppVersion}-x64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
WizardStyle=modern
SetupIconFile=..\assets\fluxodm.ico
UninstallDisplayIcon={app}\fluxodm.exe
Compression=lzma2
SolidCompression=yes
DisableProgramGroupPage=yes
CloseApplications=yes
RestartApplications=no
Uninstallable=yes
[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"
[CustomMessages]
brazilianportuguese.UpdatePreference=Procurar atualizações ao iniciar
english.UpdatePreference=Check for updates at startup
brazilianportuguese.UpdateGroup=Atualizações:
english.UpdateGroup=Updates:
[Tasks]
Name: "checkupdates"; Description: "{cm:UpdatePreference}"; GroupDescription: "{cm:UpdateGroup}"
Name: "desktopicon"; Description: "Criar um atalho na área de trabalho"; GroupDescription: "Atalhos:"; Flags: unchecked
Name: "BraveChrome"; Description: "Brave e Chrome (integração compartilhada)"; GroupDescription: "Integrar aos navegadores (a extensão aparece para ativar)"; Flags: unchecked
Name: "Edge"; Description: "Edge"; GroupDescription: "Integrar aos navegadores (a extensão aparece para ativar)"; Flags: unchecked
[Registry]
Root: HKCU; Subkey: "Software\Google\Chrome\Extensions\cjiphijefhdnifffnohppmlphmahecff"; ValueType: string; ValueName: "update_url"; ValueData: "https://clients2.google.com/service/update2/crx"; Tasks: BraveChrome; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\BraveSoftware\Brave-Browser\Extensions\cjiphijefhdnifffnohppmlphmahecff"; ValueType: string; ValueName: "update_url"; ValueData: "https://clients2.google.com/service/update2/crx"; Tasks: BraveChrome; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Edge\Extensions\cjiphijefhdnifffnohppmlphmahecff"; ValueType: string; ValueName: "update_url"; ValueData: "https://clients2.google.com/service/update2/crx"; Tasks: Edge; Flags: uninsdeletekey
[Files]
Source: "..\target\flowdm-v018\package\vc_redist.x64.exe"; Flags: dontcopy
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
[Icons]
Name: "{autoprograms}\FlowDM - Guia de extensão"; Filename: "{app}\LEIA-ME.txt"
Name: "{autoprograms}\FlowDM"; Filename: "{app}\fluxodm.exe"
Name: "{autodesktop}\FlowDM"; Filename: "{app}\fluxodm.exe"; Tasks: desktopicon
[InstallDelete]
Type: files; Name: "{autoprograms}\FluxoDM.lnk"; Check: UpgradingExistingInstall
Type: files; Name: "{autoprograms}\FluxoDM - Guia de extensão.lnk"; Check: UpgradingExistingInstall
Type: files; Name: "{autodesktop}\FluxoDM.lnk"; Check: UpgradingExistingInstall and WizardIsTaskSelected('desktopicon')
[UninstallRun]
Filename: "{app}\FluxoDM-Browser.exe"; Parameters: "--uninstall"; Flags: skipifdoesntexist waituntilterminated; RunOnceId: "UninstallFluxoDMNativeHost"
[UninstallDelete]
Type: files; Name: "{app}\native-host.json"
[Code]
procedure InitializeWizard;
begin
  WizardForm.TasksList.Offset := ScaleX(12);
  WizardForm.TasksList.MinItemHeight := ScaleY(22);
  WizardForm.RunList.Offset := ScaleX(12);
  WizardForm.RunList.MinItemHeight := ScaleY(22);
end;

function VcRuntimeInstalled: Boolean;
var Installed, Major, Minor, Build: Cardinal;
begin
  Result := RegQueryDWordValue(HKLM64, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64', 'Installed', Installed) and (Installed = 1) and
    RegQueryDWordValue(HKLM64, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64', 'Major', Major) and
    RegQueryDWordValue(HKLM64, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64', 'Minor', Minor) and
    RegQueryDWordValue(HKLM64, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64', 'Bld', Build) and
    ((Major > 14) or ((Major = 14) and ((Minor > 52) or ((Minor = 52) and (Build >= 37025))))) and
    FileExists(ExpandConstant('{sys}\vcruntime140.dll')) and FileExists(ExpandConstant('{sys}\vcruntime140_1.dll'));
end;
function PrepareToInstall(var NeedsRestart: Boolean): String;
var ResultCode: Integer;
begin
  Result := '';
  if VcRuntimeInstalled then exit;
  ExtractTemporaryFile('vc_redist.x64.exe');
  if not ShellExec('runas', ExpandConstant('{tmp}\vc_redist.x64.exe'), '/install /passive /norestart', '', SW_SHOW, ewWaitUntilTerminated, ResultCode) then
    Result := 'Não foi possível instalar as bibliotecas do Visual C++. Autorize a instalação para continuar.'
  else if (ResultCode = 3010) or (ResultCode = 1641) then begin
    NeedsRestart := True;
    Result := 'Reinicie o Windows para concluir a instalação das bibliotecas do Visual C++.';
  end else if not VcRuntimeInstalled then
    Result := 'Não foi possível preparar as bibliotecas do Visual C++. Código: ' + IntToStr(ResultCode);
end;
function UpgradingExistingInstall: Boolean;
var PreviousPath: String;
begin
  Result := RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{B8F5E58A-64C2-47C8-9E17-417119C1A711}_is1', 'InstallLocation', PreviousPath) and (CompareText(RemoveBackslashUnlessRoot(PreviousPath), RemoveBackslashUnlessRoot(WizardDirValue)) = 0);
end;
function BrowserArgs(Param: String): String;
begin
  Result := '';
  if WizardIsTaskSelected('BraveChrome') then Result := Result + ' --BraveChrome';
  if WizardIsTaskSelected('Edge') then Result := Result + ' --Edge';
end;
function ShouldPrepareBrowser: Boolean;
begin
  Result := WizardIsTaskSelected('BraveChrome') or WizardIsTaskSelected('Edge');
end;
procedure CurStepChanged(CurStep: TSetupStep);
var PreferencePath, Value: String;
begin
  if (CurStep = ssPostInstall) and not WizardSilent then begin
    PreferencePath := ExpandConstant('{localappdata}\FluxoDM-Chat\check-updates-at-startup.txt');
    if WizardIsTaskSelected('checkupdates') then Value := '1' else Value := '0';
    if not ForceDirectories(ExtractFileDir(PreferencePath)) or not SaveStringToFile(PreferencePath, Value, False) then
      Log('Unable to write startup update preference');
  end;
end;
[Run]
Filename: "{app}\FluxoDM-Browser.exe"; Parameters: "{code:BrowserArgs}"; Check: ShouldPrepareBrowser; Flags: nowait skipifsilent
Filename: "{app}\fluxodm.exe"; Description: "Iniciar FlowDM"; Flags: postinstall nowait skipifsilent
#if FlowExtensionId != ""
[Registry]
; Brave atualmente compartilha a chave do Chrome; a chave propria e preventiva.
Root: HKCU; Subkey: "Software\Google\Chrome\Extensions\{#FlowExtensionId}"; ValueType: string; ValueName: "update_url"; ValueData: "{#FlowExtensionUpdateUrl}"; Flags: uninsdeletekey; Tasks: BraveChrome
Root: HKCU; Subkey: "Software\BraveSoftware\Brave\Extensions\{#FlowExtensionId}"; ValueType: string; ValueName: "update_url"; ValueData: "{#FlowExtensionUpdateUrl}"; Flags: uninsdeletekey; Tasks: BraveChrome
Root: HKCU; Subkey: "Software\Microsoft\Edge\Extensions\{#FlowExtensionId}"; ValueType: string; ValueName: "update_url"; ValueData: "{#FlowExtensionUpdateUrl}"; Flags: uninsdeletekey; Tasks: Edge
#endif

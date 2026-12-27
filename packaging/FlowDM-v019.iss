; IDs das extensões oficiais nas lojas; a aprovação da Chrome Web Store ainda pode estar pendente.
#define ChromeStoreExtensionId "cjiphijefhdnifffnohppmlphmahecff"
#define ChromeStoreUpdateUrl "https://clients2.google.com/service/update2/crx"
#define EdgeStoreExtensionId "ekcndpjplneiebpfchciobpfkhiegfpn"
#define EdgeStoreUpdateUrl "https://edge.microsoft.com/extensionwebstorebase/v1/crx"
; Instalador 0.1.9: Brave/Chrome compartilham a integração; Edge usa a própria extensão da loja.
#define AppVersion "0.1.9"
[Setup]
AppId={{B8F5E58A-64C2-47C8-9E17-417119C1A711}
AppName=FlowDM
AppVersion={#AppVersion}
AppPublisher=Andre Luz
DefaultDirName={autopf}\FluxoDM
DefaultGroupName=FlowDM
OutputDir=..\target\flowdm-v019\package
OutputBaseFilename=FlowDM-Setup-{#AppVersion}-x64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
WizardStyle=modern
ShowLanguageDialog=yes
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
brazilianportuguese.StartupPreference=Iniciar o FlowDM com o Windows
english.StartupPreference=Start FlowDM with Windows
brazilianportuguese.StartupGroup=Inicialização:
english.StartupGroup=Startup:
[Tasks]
Name: "checkupdates"; Description: "{cm:UpdatePreference}"; GroupDescription: "{cm:UpdateGroup}"
Name: "startup"; Description: "{cm:StartupPreference}"; GroupDescription: "{cm:StartupGroup}"; Flags: checkedonce
Name: "desktopicon"; Description: "Criar um atalho na área de trabalho"; GroupDescription: "Atalhos:"
Name: "BraveChrome"; Description: "Brave e Chrome (integração compartilhada)"; GroupDescription: "Preparar integração e oferecer extensão oficial na loja"; Flags: unchecked
Name: "Edge"; Description: "Edge"; GroupDescription: "Preparar integração e oferecer extensão oficial na loja"; Flags: unchecked
[Files]
Source: "..\target\flowdm-v019\package\vc_redist.x64.exe"; Flags: dontcopy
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
  Result := '--installer-sync';
  if WizardIsTaskSelected('BraveChrome') then Result := Result + ' --BraveChrome';
  if WizardIsTaskSelected('Edge') then Result := Result + ' --Edge';
end;
procedure CurStepChanged(CurStep: TSetupStep);
var PreferencePath, Value, ExistingStartup, StartupCommand: String;
begin
  if CurStep = ssPostInstall then begin
    StartupCommand := '"' + ExpandConstant('{app}\fluxodm.exe') + '" --tray';
    if WizardIsTaskSelected('startup') then begin
      if not RegWriteStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'FluxoDM', StartupCommand) then
        Log('Unable to write FlowDM startup command');
    end else if UpgradingExistingInstall and RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'FluxoDM', ExistingStartup) and
      (CompareText(ExistingStartup, StartupCommand) = 0) then begin
      if not RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'FluxoDM') then
        Log('Unable to remove FlowDM startup command');
    end;
    if not WizardSilent then begin
      PreferencePath := ExpandConstant('{localappdata}\FluxoDM-Chat\check-updates-at-startup.txt');
      if WizardIsTaskSelected('checkupdates') then Value := '1' else Value := '0';
      if not ForceDirectories(ExtractFileDir(PreferencePath)) or not SaveStringToFile(PreferencePath, Value, False) then
        Log('Unable to write startup update preference');
    end;
  end;
end;
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var ExistingStartup, StartupCommand: String;
begin
  if CurUninstallStep = usUninstall then begin
    StartupCommand := '"' + ExpandConstant('{app}\fluxodm.exe') + '" --tray';
    if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'FluxoDM', ExistingStartup) and
      (CompareText(ExistingStartup, StartupCommand) = 0) then
      RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'FluxoDM');
  end;
end;
[Run]
Filename: "{app}\FluxoDM-Browser.exe"; Parameters: "{code:BrowserArgs}"; Flags: runhidden waituntilterminated
Filename: "{app}\fluxodm.exe"; Description: "Iniciar FlowDM"; Flags: postinstall nowait skipifsilent

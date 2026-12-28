; IDs das extensões oficiais nas lojas; a aprovação da Chrome Web Store ainda pode estar pendente.
#define ChromeStoreExtensionId "cjiphijefhdnifffnohppmlphmahecff"
#define ChromeStoreUpdateUrl "https://clients2.google.com/service/update2/crx"
#define EdgeStoreExtensionId "ekcndpjplneiebpfchciobpfkhiegfpn"
#define EdgeStoreUpdateUrl "https://edge.microsoft.com/extensionwebstorebase/v1/crx"
; Instalador de teste 0.2.1: inclui o fechamento gracioso do FlowDM antes de instalar ou desinstalar.
#define AppVersion "0.2.1"
[Setup]
AppId={{B8F5E58A-64C2-47C8-9E17-417119C1A711}
AppName=FlowDM
AppVersion={#AppVersion}
AppPublisher=Andre Luz
DefaultDirName={autopf}\FluxoDM
DefaultGroupName=FlowDM
OutputDir=..\target\flowdm-item09\package
OutputBaseFilename=FlowDM-Item09-Test-x64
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
Name: "BraveChrome"; Description: "Brave e Chrome (registro compartilhado com Opera)"; GroupDescription: "Preparar integração e abrir a loja se a extensão faltar"; Flags: checkedonce
Name: "Opera"; Description: "Opera (registro compartilhado com Brave e Chrome)"; GroupDescription: "Preparar integração e abrir a loja se a extensão faltar"; Flags: unchecked
Name: "Edge"; Description: "Edge"; GroupDescription: "Preparar integração e abrir a loja se a extensão faltar"; Flags: checkedonce
Name: "Firefox"; Description: "Mozilla Firefox (extensão temporária de teste)"; GroupDescription: "Preparar integração"; Flags: unchecked
[Files]
Source: "..\target\flowdm-item09\package\vc_redist.x64.exe"; Flags: dontcopy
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
Type: files; Name: "{app}\native-host-firefox.json"
[Code]
const
  WM_COMMAND = $0111;
  ID_FLOWDM_TRAY_EXIT = 199;
  SMTO_ABORTIFHUNG = $0002;
  SYNCHRONIZE = $00100000;
  WAIT_OBJECT_0 = 0;
  WAIT_TIMEOUT = $00000102;

var
  StartupTaskDefaultApplied: Boolean;

function FindWindowExW(Parent, ChildAfter: HWND; ClassName: String; WindowName: HWND): HWND;
  external 'FindWindowExW@user32.dll stdcall';
function GetWindow(Window: HWND; Command: LongWord): HWND;
  external 'GetWindow@user32.dll stdcall';
function GetWindowThreadProcessId(Window: HWND; var ProcessId: DWORD): DWORD;
  external 'GetWindowThreadProcessId@user32.dll stdcall';
function OpenMutexW(DesiredAccess: DWORD; InheritHandle: BOOL; Name: String): THandle;
  external 'OpenMutexW@kernel32.dll stdcall';
function OpenProcess(DesiredAccess: DWORD; InheritHandle: BOOL; ProcessId: DWORD): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function SendMessageTimeoutW(Window: HWND; Msg: LongWord; WParam: LongWord; LParam: LongInt;
  Flags, Timeout: LongWord; var MessageResult: DWORD): LongWord;
  external 'SendMessageTimeoutW@user32.dll stdcall';
function WaitForSingleObject(Handle: THandle; Milliseconds: DWORD): DWORD;
  external 'WaitForSingleObject@kernel32.dll stdcall';
function CloseHandle(Handle: THandle): BOOL;
  external 'CloseHandle@kernel32.dll stdcall';
procedure Sleep(Milliseconds: DWORD);
  external 'Sleep@kernel32.dll stdcall';

function FindFlowDMMainWindow(): HWND;
var
  Candidate: HWND;
begin
  Candidate := 0;
  repeat
    Candidate := FindWindowExW(0, Candidate, 'FluxoDM.Native', 0);
    if Candidate = 0 then begin
      Result := 0;
      exit;
    end;
    { All app windows share the native class. Dialogs/progress windows are
      owned; the main window is the unowned top-level window. }
    if GetWindow(Candidate, 4) = 0 then begin
      Result := Candidate;
      exit;
    end;
  until False;
end;

function CloseFlowDMForFileChange(var ErrorMessage: String): Boolean;
var
  Window: HWND;
  ProcessId: DWORD;
  ProcessHandle: THandle;
  MessageResult: DWORD;
  MutexHandle: THandle;
  Attempt: Integer;
begin
  Result := True;
  ErrorMessage := '';
  Window := FindFlowDMMainWindow();
  if Window = 0 then begin
    { A janela pode ainda estar sendo criada. Se o mutex existe, espere por
      ela; se nem o mutex existe, não há uma instância pronta para fechar. }
    for Attempt := 0 to 49 do begin
      MutexHandle := OpenMutexW(SYNCHRONIZE, False, 'Local\FluxoDM-Chat-Persistence-v1');
      if MutexHandle = 0 then exit;
      CloseHandle(MutexHandle);
      Sleep(100);
      Window := FindFlowDMMainWindow();
      if Window <> 0 then break;
    end;
  end;
  if Window = 0 then begin
    ErrorMessage := 'O FlowDM está iniciando, mas a janela não respondeu. Aguarde e tente novamente.';
    Result := False;
    exit;
  end;

  ProcessId := 0;
  GetWindowThreadProcessId(Window, ProcessId);
  if ProcessId = 0 then begin
    ErrorMessage := 'Não foi possível identificar o processo do FlowDM.';
    Result := False;
    exit;
  end;
  ProcessHandle := OpenProcess(SYNCHRONIZE, False, ProcessId);
  if ProcessHandle = 0 then begin
    ErrorMessage := 'Não foi possível aguardar o encerramento do FlowDM.';
    Result := False;
    exit;
  end;
  try
    { Use the application's tray Exit command so it saves state and stops
      workers gracefully. WM_CLOSE only hides the main window to the tray. }
    SendMessageTimeoutW(Window, WM_COMMAND, ID_FLOWDM_TRAY_EXIT, 0,
      SMTO_ABORTIFHUNG, 3000, MessageResult);
    if WaitForSingleObject(ProcessHandle, 120000) <> WAIT_OBJECT_0 then begin
      ErrorMessage := 'O FlowDM não terminou de fechar em dois minutos. Feche-o pela bandeja e tente novamente; nenhum arquivo foi trocado ou removido.';
      Result := False;
    end;
  finally
    CloseHandle(ProcessHandle);
  end;
end;

function InitializeUninstall(): Boolean;
var
  ErrorMessage: String;
begin
  Result := CloseFlowDMForFileChange(ErrorMessage);
  if not Result then
    MsgBox(ErrorMessage, mbError, MB_OK);
end;

procedure InitializeWizard;
begin
  WizardForm.TasksList.Offset := ScaleX(12);
  WizardForm.TasksList.MinItemHeight := ScaleY(22);
  WizardForm.RunList.Offset := ScaleX(12);
  WizardForm.RunList.MinItemHeight := ScaleY(22);
end;

procedure CurPageChanged(CurPageID: Integer);
var
  I: Integer;
  StartupDescription: String;
begin
  { The task list is populated when its page is shown, not during
    InitializeWizard. Find the task by its localized description instead of
    assuming a fixed index. Apply this default once so returning to the page
    does not override the user's choice. }
  if (CurPageID = wpSelectTasks) and not StartupTaskDefaultApplied then begin
    StartupDescription := ExpandConstant('{cm:StartupPreference}');
    for I := 0 to WizardForm.TasksList.Items.Count - 1 do begin
      if CompareText(WizardForm.TasksList.Items[I], StartupDescription) = 0 then begin
        WizardForm.TasksList.Checked[I] := True;
        StartupTaskDefaultApplied := True;
        break;
      end;
    end;
  end;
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
var ResultCode: Integer; ErrorMessage: String;
begin
  Result := '';
  if not CloseFlowDMForFileChange(ErrorMessage) then begin
    Result := ErrorMessage;
    exit;
  end;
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
  if WizardIsTaskSelected('BraveChrome') or WizardIsTaskSelected('Opera') then Result := Result + ' --BraveChrome';
  if WizardIsTaskSelected('Edge') then Result := Result + ' --Edge';
  if WizardIsTaskSelected('Firefox') then Result := Result + ' --Firefox';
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

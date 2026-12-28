#define Name "Mosa Native"
#define Exe "mosa-native.exe"
#define Build "..\target\release"
#define Url "https://github.com/esteban-abanto-2709/mosa-native"

[Setup]
AppId={{CDA883CE-4A3F-4689-A35F-6B8ED5C05BE7}
AppName={#Name}
AppVersion={#GetStringFileInfo(Build + "\" + Exe, "ProductVersion")}
AppVerName={#Name}
AppPublisher={#Name}
AppPublisherURL={#Url}
VersionInfoVersion={#GetVersionNumbersString(Build + "\" + Exe)}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
DefaultDirName={autopf}\{#Name}
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableFinishedPage=yes
CloseApplications=no
SetupIconFile=..\crates\app\assets\icon.ico
UninstallDisplayIcon={app}\{#Exe}
WizardStyle=modern dynamic
SolidCompression=yes
OutputDir={#Build}
OutputBaseFilename=mosa-native-setup

[Files]
Source: "{#Build}\{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Build}\mosa.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Build}\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#Name}"; Filename: "{app}\{#Exe}"

[Run]
Filename: "{app}\{#Exe}"; Flags: nowait skipifsilent

[Code]
const
  BM_CLICK = $00F5;

function IsOpen(Exe: String): Boolean;
begin
  Result := False;
  if FileExists(Exe) then
    try
      TFileStream.Create(Exe, fmOpenReadWrite or fmShareExclusive).Free;
    except
      Result := True;
    end;
end;

function WaitUntilClosed(Folder: String): Boolean;
begin
  Result := True;
  while Result and IsOpen(Folder + '\{#Exe}') do
    Result := SuppressibleMsgBox('{#Name} is open. Close all its windows and try again.',
      mbError, MB_RETRYCANCEL, IDCANCEL) = IDRETRY;
end;

function InitializeSetup: Boolean;
begin
  Result := WaitUntilClosed(ExpandConstant('{autopf}\{#Name}'));
end;

function InitializeUninstall: Boolean;
begin
  Result := WaitUntilClosed(ExpandConstant('{app}'));
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpReady then
    PostMessage(WizardForm.NextButton.Handle, BM_CLICK, 0, 0);
end;

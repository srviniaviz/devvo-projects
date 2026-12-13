; Instalador do devvo (Inno Setup 6).
;
; Instala por usuário em %LOCALAPPDATA%\Programs\devvo, sem pedir
; administrador, para que a auto-atualização rode em silêncio.
;
; Compilar:  iscc /DAppVersion=0.1.0 installer\devvo.iss
; Saída:     dist\devvo-setup-<versão>.exe

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceExe
  #define SourceExe "..\target\release\devvo.exe"
#endif

[Setup]
; Nunca mude o AppId: é por ele que o Windows reconhece instalações anteriores.
AppId={{1D2788E1-754C-4D2F-A97D-7603D8E01538}
AppName=devvo
AppVersion={#AppVersion}
AppVerName=devvo {#AppVersion}
AppPublisher=srviniaviz
AppPublisherURL=https://github.com/srviniaviz/devvo-projects
AppSupportURL=https://github.com/srviniaviz/devvo-projects/issues
AppUpdatesURL=https://github.com/srviniaviz/devvo-projects/releases
DefaultDirName={autopf}\devvo
DefaultGroupName=devvo
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=devvo-setup-{#AppVersion}
SetupIconFile=devvo.ico
UninstallDisplayIcon={app}\devvo.exe
UninstallDisplayName=devvo
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; fecha o devvo aberto antes de trocar o executável (atualização)
CloseApplications=force
RestartApplications=no

[Languages]
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "devvo.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\devvo"; Filename: "{app}\devvo.exe"
Name: "{autodesktop}\devvo"; Filename: "{app}\devvo.exe"; Tasks: desktopicon

[Run]
; runasoriginaluser: mesmo quando a instalação foi como administrador, o app
; (e os terminais que ele abre) roda como o usuário normal, igual ao menu Iniciar.
; instalação normal: oferece abrir no fim
Filename: "{app}\devvo.exe"; Description: "{cm:LaunchProgram,devvo}"; Flags: nowait postinstall skipifsilent runasoriginaluser
; atualização silenciosa feita pelo próprio app: reabre sozinho
Filename: "{app}\devvo.exe"; Flags: nowait runasoriginaluser; Check: ShouldRelaunch

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\Temp\devvo-update"

[Code]
function ShouldRelaunch(): Boolean;
begin
  Result := WizardSilent() and (ExpandConstant('{param:RELAUNCH|0}') = '1');
end;

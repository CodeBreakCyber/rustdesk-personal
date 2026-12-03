; Instalador normal (Inno Setup) del build personal: instala en Archivos de
; programa, crea accesos y registra el servicio, como el instalador oficial.
; Se compila en CI despues de `build.py`.

#define AppName "RustDesk"
#define AppVersion "1.5.3"
#define SrcDir "..\flutter\build\windows\x64\runner\Release"

[Setup]
AppId={{7C1D2F42-9C43-4C0E-9A5B-2E7B7A2E4B19}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=RustDesk
DefaultDirName={autopf}\RustDesk
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
OutputDir=..\dist
OutputBaseFilename=RustDesk-Personal-{#AppVersion}-setup
Compression=lzma2
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64
PrivilegesRequired=admin
UninstallDisplayIcon={app}\rustdesk.exe
WizardStyle=modern

[Files]
Source: "{#SrcDir}\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\rustdesk.exe"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\rustdesk.exe"

[Run]
Filename: "{app}\rustdesk.exe"; Parameters: "--install-service"; Flags: runhidden waituntilterminated; StatusMsg: "Registrando el servicio..."
Filename: "{app}\rustdesk.exe"; Description: "Abrir {#AppName}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\rustdesk.exe"; Parameters: "--uninstall-service"; Flags: runhidden waituntilterminated

[UninstallDelete]
Type: filesandordirs; Name: "{app}\data"

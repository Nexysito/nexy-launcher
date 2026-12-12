; Instalador de NexyLauncher 2.0 (Inno Setup 6)
; Instalación por usuario en %LOCALAPPDATA%\NexyLauncher.
; Los datos de la app se guardan aparte en %APPDATA%\NexyLauncher.

#define AppName "NexyLauncher"
#define AppVersion "2.0.0"
#define AppPublisher "Nexysito"
#define AppExe "nexy-launcher.exe"
#define ProjectRoot ".."

[Setup]
AppId={{B7E3B5A4-3F6C-4D9A-9C2B-6F1E8A7D5C31}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL=https://github.com/Nexysito/nexy-launcher
AppSupportURL=https://github.com/Nexysito/nexy-launcher
AppUpdatesURL=https://github.com/Nexysito/nexy-launcher/releases/latest
DefaultDirName={localappdata}\NexyLauncher
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir={#ProjectRoot}\dist
OutputBaseFilename=NexyLauncher-Setup
SetupIconFile={#ProjectRoot}\nexy-launcher-rs\crates\nexy-app\assets\logo.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName} {#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
RestartApplications=no
MinVersion=10.0

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "{#ProjectRoot}\nexy-launcher.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ProjectRoot}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ProjectRoot}\nexy-launcher-rs\crates\nexy-app\assets\logo.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{app}\logo.ico"; WorkingDir: "{app}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{app}\logo.ico"; WorkingDir: "{app}"

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#StringChange(AppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

#ifndef CullrVersion
  #error Pass /DCullrVersion=<version> when compiling the installer
#endif
#ifndef CullrStage
  #error Pass /DCullrStage=<absolute staging path> when compiling the installer
#endif
#ifndef CullrOutput
  #error Pass /DCullrOutput=<absolute output path> when compiling the installer
#endif

[Setup]
AppId=Cullr
AppName=Cullr
AppVersion={#CullrVersion}
DefaultDirName={localappdata}\Programs\Cullr
DefaultGroupName=Cullr
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19045
SetupIconFile=..\..\crates\cullr-app\assets\cullr.ico
UninstallDisplayIcon={app}\cullr.exe
OutputDir={#CullrOutput}
OutputBaseFilename=Cullr-Setup-x64
Compression=lzma2
SolidCompression=yes

[Files]
Source: "{#CullrStage}\cullr.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#CullrStage}\LICENSE-MIT"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#CullrStage}\LICENSE-APACHE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Cullr"; Filename: "{app}\cullr.exe"

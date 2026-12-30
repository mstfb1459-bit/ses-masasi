; Ses Masası kurulum programı: ISCC /DKaynak=<release klasörü> kurulum.iss
#define Ad "Ses Masası"
#define Kimlik "F2A3D70C-CCD1-5E03-8433-2A5C3F756CDB"
#define Exe "SesMasasi.exe"
#ifndef Kaynak
  #define Kaynak SourcePath + "..\target\release"
#endif
#define Surum GetStringFileInfo(Kaynak + "\" + Exe, "ProductVersion")
#define Site "https://github.com/mstfb1459-bit/ses-masasi"
#ifndef Cikti
  #define Cikti SourcePath + "..\indir"
#endif
#define CiktiAdi "SesMasasi-Setup"
#define Simge SourcePath + "logo.ico"
#define Resim SourcePath + "logo.png"
#define YanResim SourcePath + "yan.png"
#define Kilit "Local\Corseus.SesMasasi"
#define Veri "{localappdata}\Corseus\SesMasasi"

#include "sablon.iss"

[Files]
Source: "{#Kaynak}\{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Corseus SesMasasi"; Flags: uninsdeletevalue

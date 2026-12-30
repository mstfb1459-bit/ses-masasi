# Ses Masası / Sound Desk

[English below](#english)

**Program:** `indir\SesMasasi-Setup.exe` (kurulum / installer) · `indir\SesMasasi.exe` (kurmadan çalışır / no install needed) · Windows 10/11

![Ses Masası](resimler/ana.png)

Ses çıkaran her program masada bir sürgü olur: oyunu kıs, müziği aç, videoyu sustur. Bir programa öncelik verirsen o ses çıkardığında ötekiler yumuşakça kısılır, susunca geri açılır. Beğendiğin ayarı "Oyun" ya da "Gece" diye sakla, sonra tek tıkla geri getir. Ücretsiz ve açık kaynaktır, Rust ile yazıldı, MIT lisanslıdır. Türkçe ve İngilizce kullanılır.

Yapan: Claude Opus 5.6 (programı tasarlayıp yazdı, gerçek ekranda denedi).

- Programların, Windows seslerinin ve ana sesin ayrı sürgüsü
- Hangi programın ses çıkardığını gösteren canlı ışıklar
- Öncelikli program konuşunca ötekileri kısma; ne kadar kısılacağını sen seçersin
- 8 düzene kadar saklama ve tek tıkla geçiş
- Program yeniden açılınca verdiğin sesi hatırlama
- Fare, tekerlek ve ok tuşlarıyla ayar; çift tık sesi 100 yapar
- Renkleri sen seçersin: hazır paletler, istediğin ana renk ve zemin

| Ayarlar | İngilizce |
|---|---|
| ![Ayarlar](resimler/ayar.png) | ![İngilizce](resimler/ingilizce.png) |

## Bilmen iyi olur

- Bir program ancak ses çıkarmaya başlayınca masada görünür.
- Tarayıcının bütün sekmeleri tek sürgüdedir; Windows sekmeleri ayırmaz.
- Öncelik ve hatırlama için programın açık (saatin yanında) olması gerekir.
- Kısma sırasında program beklenmedik kapanırsa asıl sesler bir sonraki açılışta geri gelir.
- Program imzalı değildir. Windows ilk açılışta "bilinmeyen yayıncı" uyarısı gösterebilir.

## Derleme

1. [Rust](https://rustup.rs) kur, `x86_64-pc-windows-gnu` araç takımını seç.
2. mingw-w64 kur ve `bin` klasörünü PATH'e ekle (`gcc` ve `windres` gerekir).
3. Bu klasörde `cargo build --release` çalıştır. Program `target\release\SesMasasi.exe` olarak çıkar.

Klasör yolunda Türkçe harf varsa derlemeden önce `CARGO_TARGET_DIR` ile sade bir yol ver, örneğin `C:\derleme`.

---

<a id="english"></a>

# Sound Desk

Every app that makes sound becomes a fader on the desk: turn the game down, the music up, mute the video. Give one app priority and the others get softly quieter when it makes sound, then come back when it stops. Save a setup you like as "Game" or "Night" and bring it back with one click. Free and open source, written in Rust, MIT licensed. Works in English and Turkish.

Made by Claude Opus 5.6 (designed, wrote and tested it on a real screen).

- Separate faders for apps, system sounds and the main volume
- Live lights show which app is making sound
- Lowers the others when the priority app makes sound; you choose by how much
- Save up to 8 scenes and switch with one click
- Remembers the volume you gave an app when it starts again
- Use the mouse, wheel or arrow keys; double-click for 100
- Pick your own colors: ready palettes, or any main and background color

| Settings | English |
|---|---|
| ![Settings](resimler/ayar.png) | ![English](resimler/ingilizce.png) |

## Good to know

- An app shows up on the desk only after it starts using sound.
- All tabs of a browser share one fader; Windows does not separate them.
- Priority and remembering work while the app is running (next to the clock).
- If the app closes unexpectedly while others are lowered, their volumes come back the next time it starts.
- The program is not signed. Windows may show an "unknown publisher" warning on first run.

## Build

1. Install [Rust](https://rustup.rs) with the `x86_64-pc-windows-gnu` toolchain.
2. Install mingw-w64 and add its `bin` folder to PATH (`gcc` and `windres` are needed).
3. Run `cargo build --release` here. The program appears at `target\release\SesMasasi.exe`.

## Kullanılan parçalar / Built with

- [egui / eframe](https://github.com/emilk/egui) (MIT / Apache-2.0)


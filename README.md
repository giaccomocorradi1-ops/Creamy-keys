<div align="center">

# ⌨️ Luditech Creamy Keys

### Motore audio meccanico globale per tastiera e mouse scritto in Rust — qualità da studio, ~3 MB di RAM, 0% CPU in idle.

![Rust](https://img.shields.io/badge/Rust-2021-orange?style=for-the-badge&logo=rust)
![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D6?style=for-the-badge&logo=windows)
![Audio](https://img.shields.io/badge/Audio-WASAPI%2032--bit%20F32-7C3AED?style=for-the-badge)
![RAM](https://img.shields.io/badge/RAM-~3.1%20MB-22C55E?style=for-the-badge)
![Binary](https://img.shields.io/badge/EXE-1.21%20MB%20Standalone-A855F7?style=for-the-badge)

</div>

---

## ✨ Cos'è Luditech Creamy Keys?

**Luditech Creamy Keys** è un'applicazione desktop nativa per Windows scritta interamente in **Rust** che porta su tutto il sistema operativo (browser, Discord, IDE, giochi, documenti) l'esperienza sonora realistica di una tastiera meccanica custom e dei click del mouse — **senza dipendenze esterne, senza Electron, senza console e con un consumo di memoria microscopico**.

L'engine audio e la logica di selezione/variazione dei campioni replicano 1:1 il sistema *Creamy Keys* del client **Luditech**, con 128 campioni Ogg Vorbis a 48 kHz incorporati direttamente nell'eseguibile singolo da `1,21 MB`.

---

## 🎯 Caratteristiche Principali

- **🎧 Qualità Audio Studio tramite WASAPI Nativo (`cpal`)**
  - Usa direttamente **Windows WASAPI Shared Mode** nel formato nativo del dispositivo audio (es. Stereo `48 kHz` / `44.1 kHz` / `96 kHz` a `32-bit F32`), identico al percorso audio di OpenAL Soft.
  - **Interpolazione cubica Catmull-Rom a 4 punti**: mantiene i transienti nitidi e naturali anche con variazioni di pitch e ricampionamento in tempo reale.
  - **Stream continuo senza glitch**: zero click di riavvio, zero buffer underrun, zero tagli sull'attacco dei tasti.
  - **Soft-limiter trasparente**: lineare al 100% fino al 90% della scala piena, con compressione morbida `tanh` solo sui picchi estremi durante digitazione molto rapida.
  - **Riconnessione automatica (Hot-Swap)**: se colleghi o scolleghi cuffie/casse o cambi output predefinito su Windows, lo stream si riaggancia da solo senza riavviare l'app.
  - **Sicuro su cuffie 5.1 / 7.1**: instrada il segnale pulito su Front-Left e Front-Right evitando rimbombi sul canale LFE/subwoofer.

- **⚡ Prestazioni & Footprint Estremi**
  - **~3,13 MB** Private Memory / **~2,88 MB** Working Set (decodifica on-demand solo dello stile attivo + rilascio immediato della memoria temporanea con `K32EmptyWorkingSet`).
  - **0,0% CPU in idle**: il thread UI resta sospeso su `GetMessageW` e la callback WASAPI azzera il buffer in meno di 1 µs quando nessuna voce è attiva.
  - **Eseguibile singolo da 1,21 MB**: tutti i 128 file `.ogg` sono embeddati via `include_bytes!`, nessuna DLL o cartella esterna richiesta.
  - **Zero lag sugli input**: cattura globale tramite **Win32 Raw Input (`RIDEV_INPUTSINK`)** — nessun hook invasivo `WH_KEYBOARD_LL` che possa rallentare giochi competitivi o il mouse ad alto polling rate.

- **🎹 Realismo Meccanico 1:1**
  - **Suoni separati per pressione (`press`) e rilascio (`release`)** con volume indipendente del rilascio (`85%`).
  - **Campioni dedicati per Barra Spaziatrice e Invio** (`press_13` / `press_14`) più 12 varianti per gli altri tasti.
  - **Variazione naturale anti-ripetizione**: ogni tasto ruota tra più registrazioni evitando l'effetto "mitragliatrice", con micro-variazioni di pitch e dinamica (tocco) realistiche.
  - **Supporto completo Mouse & Rotellina**: click sinistro (3 varianti + 3 rilasci), destro (3 varianti + 3 rilasci), centrale e scorrimento rotellina su/giù con debounce da `9 ms`.

- **🖥️ System Tray Nativa Windows**
  - Icona custom **Luditech** viola disegnata in memoria (nessun `.ico` esterno).
  - Menu rapido con tasto destro o sinistro per cambiare **Stile**, **Volume** (`15%–100%`), **Tono/Pitch** (`Profondo`, `Normale`, `Brillante`), attivare/disattivare tastiera, mouse e rotellina.
  - **Pausa automatica su Minecraft**: rileva la finestra `GLFW30` di Minecraft / Luditech per evitare doppi suoni quando il modulo in-game è già attivo.
  - **Avvio automatico con Windows** integrato (toggle diretto nel Registro `HKCU\...\Run`).
  - **Persistenza automatica** delle impostazioni in `%APPDATA%\LuditechCreamyKeys\config.ini`.

---

## 🎵 Stili Sonori Inclusi (128 Campioni @ 48 kHz)

| Stile | Carattere | Campioni Tastiera |
| :--- | :--- | :--- |
| **Creamy** *(default)* | Morbido, fluido e cremoso (*Soft & smooth*) | 14 press + 14 release |
| **Clacky** | Secco, brillante e definito (*Crisp & bright*) | 14 press + 14 release |
| **Thocky** | Profondo, caldo e rotondo (*Deep & rounded*) | 14 press + 14 release |
| **Honey Creamy** | Caldo, avvolgente e morbido (*Warm & mellow*) | 14 press + 14 release |
| **Mouse & Scroll** | Left / Right / Middle press & release + Scroll Up / Down | 16 campioni dedicati |

---

## 📊 Benchmark (Windows 11 x64 — Release Build)

| Metrica | Valore Misurato |
| :--- | :--- |
| Dimensione binario (`luditech-creamy-keys.exe`) | **1,21 MB** (tutti i 128 `.ogg` inclusi) |
| Private Memory (RAM dedicata) | **~3,13 MB** |
| Working Set | **~2,88 MB** |
| Utilizzo CPU in idle | **0,0%** |
| Polifonia massima simultanea | **32 voci** |
| Sample rate sorgente | **48.000 Hz** (adattato al device nativo) |

---

## 🚀 Download & Utilizzo Rapido

1. Scarica `luditech-creamy-keys.exe` dalla sezione **[Releases](../../releases)** (oppure compilalo dai sorgenti).
2. Avvia `luditech-creamy-keys.exe` (non apre finestre, compare subito l'icona viola **L** nella barra delle applicazioni in basso a destra).
3. Clicca sull'icona nella tray per scegliere:
   - **Stile Suono** (con anteprima immediata al cambio)
   - **Volume** (`15%`, `30%`, `50%`, `70%`, `85%`, `100%`)
   - **Tono (Pitch)** (`Profondo 0.94x`, `Normale 1.00x`, `Brillante 1.06x`)
   - **Tastiera / Click Mouse / Rotellina**
   - **Pausa su Minecraft** e **Avvia con Windows**

> **Configurazione avanzata**: puoi modificare manualmente `%APPDATA%\LuditechCreamyKeys\config.ini` per impostare valori personalizzati di `volume`, `pitch` (`0.88`–`1.12`) e `variation` (`0.00`–`0.08`).

---

## 🛠️ Compilazione dai Sorgenti

### Prerequisiti
- **Windows 10 / 11** (x64)
- **Rust toolchain** (`rustup` + `cargo`, supporta sia `x86_64-pc-windows-msvc` sia `x86_64-pc-windows-gnu`)

### Comandi

```powershell
# Clona la repository
git clone https://github.com/giaccomocorradi1-ops/Creamy-keys.git
cd Creamy-keys

# Esegui i test di verifica audio & decoding
cargo test -- --nocapture

# Compila l'eseguibile release ottimizzato (LTO + strip + opt-level="z")
cargo build --release
```

Il binario finale verrà generato in:
```text
target/release/luditech-creamy-keys.exe
```

---

## 🏗️ Architettura del Progetto

```text
├── Cargo.toml            # Dipendenze minimali (cpal, lewton, windows-sys) + profilo release LTO/strip
├── src/
│   ├── main.rs           # Event loop Win32, Raw Input globale, System Tray, icona procedurale, autostart
│   ├── audio.rs          # Mixer polifonico 32 voci su WASAPI nativo (cpal), Catmull-Rom 4-pt, hot-swap
│   ├── creamy.rs         # Logica 1:1 di selezione campioni, PRNG xorshift64*, pitch/touch variation, debounce
│   ├── sounds.rs         # Asset embeddati via include_bytes! e decodifica Ogg Vorbis on-demand
│   └── config.rs         # Configurazione tipizzata e persistenza INI in %APPDATA%
└── assets/
    ├── creamy/           # 28 campioni Ogg Vorbis 48 kHz (press_01..14, release_01..14)
    ├── clacky/           # 28 campioni Ogg Vorbis 48 kHz
    ├── thocky/           # 28 campioni Ogg Vorbis 48 kHz
    ├── honey_creamy/     # 28 campioni Ogg Vorbis 48 kHz
    └── mouse_*.ogg       # 16 campioni per mouse (L/R/M press & release) e scroll wheel
```

---

<div align="center">
Made with 🦀 Rust — <strong>Luditech Audio Engine</strong>
</div>

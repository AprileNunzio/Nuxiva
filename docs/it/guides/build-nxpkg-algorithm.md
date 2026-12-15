[🇬🇧 English](../../en/guides/build-nxpkg-algorithm.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/guides/build-nxpkg-algorithm.md) · [🇪🇸 Español](../../es/guides/build-nxpkg-algorithm.md)

# Creare e firmare pacchetti algoritmo `.nxpkg`

## 1. Spiegato semplice (per tutti)
Immagina i pacchetti `.nxpkg` come **mattoncini LEGO sicuri per l'intelligenza**.
Vuoi un algoritmo migliore per riconoscere le mani o pianificare un braccio? Incastri il nuovo `.nxpkg` dalla porta `8080`. Se si blocca, Nuxiva torna istantaneamente all'algoritmo nativo senza mai fermare il robot!

## 2. Guida pratica
1. Crea lo scheletro per uno slot anatomico (es. `senses.vision.gesture`).
2. Dichiara permessi minimi in `manifest.json` (`network: false`, `filesystem: "none"`, `actuators: false`).
3. Esegui i test di contratto e firma il pacchetto con la tua chiave Ed25519.
4. Installa dalla **Porta 8080 → Algoritmi**: l'**Auto-Fit** verifica automaticamente compatibilità RAM/VRAM/CPU.

## 3. Specifica tecnica e scientifica
- **Sandbox**: import vietati (`subprocess`, `socket`, I/O disco diretto) bloccati sia in CI (`scripts/ci/fs_boundary.py`) che a runtime.
- **Firma crittografica**: ogni archivio `.nxpkg` è verificato tramite firma Ed25519 e impronta autore.
- **Fallback deterministico**: in caso di errore o timeout, lo slot rientra automaticamente sul motore nativo Rust (es. `nuxiva_gesture_core`).

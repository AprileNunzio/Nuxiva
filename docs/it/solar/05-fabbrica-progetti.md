# Solar 05: fabbrica di progetti

Un profilo è un pacchetto dichiarativo: scheletro, toolchain, comandi, anteprima, artefatti e controlli. Nessun profilo contiene codice eseguibile all'apertura.

## 1. Manifest `profile.toml`
```
schema_version = 1
id = "android-app"
name_key = "solar.profile.android_app"
languages = ["kotlin", "rust"]
[toolchain]
requires = [{ id = "jdk", version = "21" }, { id = "android-sdk", version = "35" }, { id = "gradle", version = "8" }]
[commands]
build = { capability = "RunScript", file = "scripts/build.ps1" }
test = { capability = "RunScript", file = "scripts/test.ps1" }
run = { capability = "LaunchApp", target = "emulator" }
[artifacts]
outputs = ["app/build/outputs/**/*.apk", "app/build/outputs/**/*.aab"]
[checks]
required = ["lint", "unit-tests", "manifest-permissions"]
[permissions]
network = ["dl.google.com", "maven.google.com", "repo1.maven.org", "services.gradle.org"]
```
`solar-templates` valida il manifest (campi noti, versioni fissate, host in elenco), genera lo scheletro con sostituzioni sicure dei nomi e registra le toolchain richieste.

## 2. Profili iniziali
| Profilo | Scheletro | Build e verifica | Artefatto |
|---|---|---|---|
| `web-static` | HTML, CSS, TypeScript, i18n a chiavi | build, controlli di accessibilità e CSP, Lighthouse | cartella `dist`, anteprima locale su porta effimera solo su loopback |
| `web-app` | frontend e API in Rust o Node | test, audit delle dipendenze, test end to end con browser guidato | contenitore o cartella di rilascio |
| `database` | schema, migrazioni, seed, test | migrazioni su copia, controllo di integrità, backup cifrato | file `.sql` e `.db`, documento dello schema |
| `windows-app` | Rust o .NET, Slint o WinUI | test, clippy, firma, scansione | `.exe`, MSI o installer Inno Setup |
| `android-app` | Kotlin o Rust con `mobile-ffi` | lint, test, emulatore | APK e AAB firmati con chiave del vault |
| `chromeos` | PWA installabile, variante Android, pacchetto Linux (Crostini) | Lighthouse PWA, test in emulatore, manifest e service worker validati | PWA, APK, `.deb` |
| `script` | Python, PowerShell, Rust | test, tipizzazione | script con ambiente bloccato |
| `3d-cad` | cartelle di scena, script Blender, disegni | operazioni del catalogo `app-bridge` | GLTF, STEP, DXF, DWG |
Altri profili si aggiungono come pacchetti firmati (`.nxpkg` già supportato dal repository per le estensioni).

## 3. Cicli trasversali
- **Git per progetto**: repository locale creato all'inizio, commit automatici dell'agente su ramo dedicato con messaggio generato e diff leggibile; nessun push senza consenso `NetConnect` e credenziale nel vault.
- **Firme**: chiavi di firma (APK, MSI, `.exe`) solo nel vault; la firma avviene in un passo guardato che non espone la chiave allo script.
- **Anteprima**: finestra o browser interno su loopback; per Android l'emulatore avviato come app esterna con consenso.
- **Qualità**: ogni profilo ha un comando di verifica unico (`verify`) che l'agente deve far passare prima di dichiarare finito un lavoro.
- **Esportazione**: archivio cifrato del progetto con manifest e hash; importazione con le stesse validazioni dei percorsi.
- **Pulizia**: cache e dipendenze per progetto eliminabili senza toccare i sorgenti; quota di spazio visibile.

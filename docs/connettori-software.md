# Connettori verso i programmi professionali

Nuxiva parla con i programmi installati sul computer tramite il binario `nuxiva-app-bridge` (crate `native/crates/app-bridge`) e lo strumento agente `app_bridge`. Ogni programma ha un connettore indipendente: se uno manca o si rompe, gli altri continuano a funzionare.

| Programma | Come comunica | Operazioni | Stato delle prove |
|---|---|---|---|
| Godot 4 | processo headless + script fisso `inspect.gd` | `probe`, `create_project`, `build_scene` (.tscn), `inspect`, `import`, `export` | provato con Godot 4.5.1 headless (Linux) |
| Unity 6 | `-batchmode -executeMethod` + bridge C# installato in `Assets/Nuxiva` | `probe`, `create_project`, `build_scene` (.unity, `dots` per ECS + Burst), `inspect`, `import`, `export` | non provato: Unity non disponibile qui |
| Unreal Engine 5 | `UnrealEditor-Cmd -run=pythonscript` + script Python fisso | `probe`, `build_scene` (.umap), `inspect`, `import` | non provato: Unreal non disponibile qui |
| Blender | processo locale con lo script di render già usato nella sandbox | `probe`, `render` | script già provato nella sandbox; avvio locale non provato su Windows |
| AutoCAD | file DXF scritto da Nuxiva; DWG via `accoreconsole` | `probe`, `drawing` | DXF provato; conversione DWG non provata |
| ArchiCAD | API JSON locale su `127.0.0.1:19723-19744` | `probe`, `query` (sola lettura), `drawing` (DXF) | non provato: ArchiCAD non disponibile qui |
| FreeCAD | `freecadcmd` + script Python fisso | `model` (solidi in mm, operazioni booleane, salva .FCStd, esporta STEP/STL/OBJ), `inspect` | provato con FreeCAD 1.0.2 (Linux) |
| Krita | `krita --export` | `probe`, `convert` (kra, ora, psd, png, jpg, tif, webp) | provato con Krita 5.2.2 (Linux, con display virtuale) |
| FFmpeg | argomenti fissi per preset, solo file locali (`-protocol_whitelist file`, `file:`) | `probe`, `media` (mp4_h264, webm_vp9, gif, mp3, wav, thumbnail; taglio e larghezza) | provato con FFmpeg 6.1.1 (Linux), tutti i preset |

## Sicurezza

- Il modello non scrive mai codice eseguibile: invia descrizioni JSON validate in Rust (`deny_unknown_fields`, limiti numerici, insiemi chiusi di forme, comandi e preset). Gli script che girano dentro i programmi sono fissi e compilati nel binario.
- Cartelle autorizzate: il file di configurazione, scritto solo dall'amministratore, elenca le cartelle (`grants`) con accesso `read` o `read_write`. Ogni percorso è relativo, senza `..`, senza `\`, senza nomi riservati di Windows (`CON`, `NUL`, ...), senza `:` e senza collegamenti simbolici; la cartella reale viene ricontrollata dopo la risoluzione.
- Estensioni ammesse per ogni connettore; la cartella interna `.nuxiva` non è scrivibile dal modello.
- Gli eseguibili vengono solo dalla configurazione, con percorso assoluto e nome atteso (`godot*`, `Unity*`, `UnrealEditor*`, `blender*`, `accoreconsole*`, `freecadcmd*`, `krita*`, `ffmpeg*`); shell e interpreti sono rifiutati.
- I processi partono con ambiente ripulito, senza input, con tempo massimo, output limitato a 1 MB e uccisione dell'intero albero di processi allo scadere.
- `mode: "plan"` mostra cosa verrebbe scritto ed eseguito senza toccare il disco.

## Configurazione

Percorso predefinito: `data/app_bridge.json` (variabile `NUXIVA_APP_BRIDGE_CONFIG`). Binario: `/opt/nuxiva-native/bin/nuxiva-app-bridge` su Linux, `native\target\release\nuxiva-app-bridge.exe` su Windows (variabile `NUXIVA_APP_BRIDGE_BIN`).

```json
{
  "grants": [
    {"alias": "giochi", "root": "C:\\Users\\nome\\Documents\\Giochi", "access": "read_write"},
    {"alias": "asset", "root": "D:\\Libreria\\Asset", "access": "read"}
  ],
  "apps": {
    "godot": {"exe": "C:\\Programmi\\Godot\\Godot_v4.5.1-stable_win64_console.exe"},
    "unity": {"exe": "C:\\Program Files\\Unity\\Hub\\Editor\\6000.0.0f1\\Editor\\Unity.exe", "timeout_seconds": 1800},
    "unreal": {"exe": "C:\\Program Files\\Epic Games\\UE_5.5\\Engine\\Binaries\\Win64\\UnrealEditor-Cmd.exe"},
    "blender": {"exe": "C:\\Program Files\\Blender Foundation\\Blender 4.5\\blender.exe"},
    "autocad": {"exe": "C:\\Program Files\\Autodesk\\AutoCAD 2025\\accoreconsole.exe"},
    "archicad": {"port": 19723},
    "freecad": {"exe": "C:\\Program Files\\FreeCAD 1.0\\bin\\freecadcmd.exe"},
    "krita": {"exe": "C:\\Program Files\\Krita (x64)\\bin\\krita.exe"},
    "ffmpeg": {"exe": "C:\\ffmpeg\\bin\\ffmpeg.exe"}
  }
}
```

## Esempi di richiesta

```json
{"app": "godot", "project": {"grant": "giochi", "path": "demo"}, "op": {"op": "create_project", "name": "Demo"}, "mode": "run"}
{"app": "godot", "project": {"grant": "giochi", "path": "demo"}, "op": {"op": "build_scene", "path": "scene/main.tscn", "scene": {}}, "mode": "run"}
{"app": "unity", "project": {"grant": "giochi", "path": "arena"}, "op": {"op": "build_scene", "path": "Assets/Scenes/Arena.unity", "scene": {}, "dots": true}, "mode": "run"}
{"app": "freecad", "project": {"grant": "giochi", "path": "meccanica"}, "op": {"op": "model", "path": "staffa.FCStd", "part": {"solids": [], "booleans": []}, "exports": ["staffa.step"]}, "mode": "run"}
{"app": "ffmpeg", "project": {"grant": "giochi", "path": "video"}, "op": {"op": "media", "source": {"grant": "asset", "path": "clip.mov"}, "output": "clip.mp4", "clip": {"preset": "mp4_h264", "width": 1280}}, "mode": "run"}
{"app": "autocad", "project": {"grant": "giochi", "path": "casa"}, "op": {"op": "drawing", "path": "pianta.dxf", "drawing": {}, "dwg": "pianta.dwg"}, "mode": "run"}
```

`scene` usa lo stesso formato dello strumento `render_3d` (Blender, Z in alto, metri). Ogni connettore converte assi e unità: Godot Y in alto, Unity Y in alto mano sinistra, Unreal Z in alto mano sinistra in centimetri.

## Limiti noti

- Unity: niente coni e tori tra le primitive; i fotogrammi chiave diventano moto costante (`NuxivaMotion`), in modalità DOTS cotto in componente ECS e mosso da un sistema Burst. Serve il pacchetto Entities (e Entities Graphics per vedere le entità).
- Unreal: niente tori; il materiale riceve solo il colore; i fotogrammi chiave sono ignorati; serve il plugin Python Editor Script attivo. Il packaging (BuildCookRun) non è ancora previsto.
- Krita su Linux richiede una sessione grafica (DISPLAY); su Windows funziona senza.
- FFmpeg non sovrascrive mai un file esistente (`-n`).
- Luci: intensità convertite in modo approssimato tra i programmi.
- Windows: l'albero di processi viene chiuso con `taskkill /T`; un Job Object dedicato richiederebbe codice `unsafe` ed è rimandato.
- Licenze: Nuxiva usa solo le interfacce pubbliche dei programmi (riga di comando, scripting dell'editor, API JSON locali) e non ridistribuisce nulla di Unity, Unreal, Autodesk o Graphisoft. I nomi dei programmi identificano solo il software con cui Nuxiva interagisce e appartengono ai rispettivi proprietari.

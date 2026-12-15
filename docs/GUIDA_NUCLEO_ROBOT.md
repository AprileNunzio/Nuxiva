# Guida al Nucleo Robotico Nuxiva

Questa guida spiega come usare **Nuxiva** come nucleo universale per costruire e controllare **qualsiasi robot fisico** — un braccio antropomorfo, un rover su ruote, un quadrupede o un umanoide completo con testa, braccia, mani, gambe e sensori tattili — senza riscrivere la mente né la sicurezza.

---

## 1. Architettura del nucleo (Percepire → Pensare → Riflessi → Agire)

Nuxiva separa il **cervello** dal **corpo** e dall'**ambiente esterno** in quattro strati indipendenti:

```text
senses/         Percezione (udito, vista, tatto, propriocezione/IMU, enterocezione)
mind/           Cognizione (memoria, ragionamento, pianificazione, modello spaziale 3D)
reflexes/       Midollo spinale (limiti fisici inviolabili, collisioni, E-Stop <1ms)
action/         Attuazione (voce, sguardo, manipolazione braccia/mani, locomozione gambe/ruote)

devices/        Driver hardware puri (CAN, Serial/RS-485, GPIO, USB, Rete, ROS 2, Matter)
embodiment/     Il CORPO del robot (geometria URDF, giunti, limiti di coppia e velocità)
habitat/        L'AMBIENTE esterno (telecamere di casa, luci, serrature nella stessa mappa 3D)
immune/         Sistema immunitario (sandbox, firme Ed25519, policy, consenso)
```

**Regola d'oro:** gli algoritmi di percezione (`senses/`) e la mente (`mind/`) non parlano mai direttamente ai motori. Ogni comando fisico attraversa `action/` e viene validato dal `SafetyGuard` in `reflexes/` prima di raggiungere i driver in `devices/`.

---

## 2. Creare un nuovo robot (Embodiment + URDF)

Per portare Nuxiva su un robot nuovo (es. `my_humanoid`), crea una cartella sotto `embodiment/my_humanoid/` partendo dal modello `embodiment/robot_template/`:

```text
embodiment/my_humanoid/
├── embodiment.toml     # Identità, trasporti hardware, limiti globali, sensi/azioni
└── robot.urdf          # Cinematica standard URDF: testa, busto, braccia, mani, gambe
```

### 2.1 File `embodiment.toml`

```toml
[embodiment]
id = "my_humanoid"
name = "My Humanoid Mk1"
kind = "humanoid"        # workstation | arm | rover | humanoid | drone | custom
urdf = "robot.urdf"

[drivers]
transports = ["can", "serial", "gpio", "usb", "network", "ros2"]

[safety]
estop_required = true
max_velocity_rad_s = 2.0
max_torque_nm = 80.0
clamp_instead_of_reject = false   # false = rifiuta comandi fuori limite (consigliato)

[senses]
hearing = ["capture", "denoise", "separation", "vad", "wakeword", "stt", "language_id"]
vision = ["detection", "face", "gesture", "gait", "depth", "slam"]
touch = ["tactile"]
proprioception = ["imu"]
interoception = ["vitals"]

[actions]
voice = ["tts"]
gaze = ["ptz"]
manipulation = ["control"]
locomotion = ["navigation"]
environment = ["domotics"]
```

Attiva il corpo impostando la variabile d'ambiente:

```bash
export NUXIVA_EMBODIMENT=my_humanoid
```

### 2.2 Cinematica URDF per testa, braccia, mani e gambe

`embodiment/robot_template/robot.urdf` include già uno scheletro completo pronto da personalizzare:
- **Busto e testa**: `waist_yaw`, `head_pan`, `head_tilt`
- **Braccio sinistro e destro**: `left_arm_shoulder`, `left_arm_elbow`, `left_gripper` (e corrispettivi `right_*`)
- **Gamba sinistra e destra**: `left_leg_hip`, `left_leg_knee`, `left_leg_ankle` (e corrispettivi `right_*`)

Ogni `<joint>` dichiara i limiti fisici reali del motore:

```xml
<joint name="left_leg_knee" type="revolute">
  <parent link="left_thigh_link"/>
  <child link="left_shin_link"/>
  <limit lower="0.0" upper="2.10" effort="80.0" velocity="1.5"/>
</joint>
```

`embodiment_safety.py` legge automaticamente l'URDF all'avvio e impone **il limite più restrittivo** tra quello del singolo giunto nell'URDF e quello globale in `[safety]`.

---

## 3. Collegare l'hardware reale (Motori, Sensori, Bus)

Organizza i driver fisici sotto `devices/drivers/` e le classi di dispositivi sotto `devices/classes/`:

| Sottosistema | Trasporto consigliato | Cartella | Note operative |
|---|---|---|---|
| Motori gambe / braccia ad alta coppia (BLDC, ODrive, MIT Cheetah) | **SocketCAN / CAN-FD** | `devices/drivers/can/` | Loop chiuso a 200–1000 Hz, telemetria coppia/temperatura |
| Servo intelligenti (Dynamixel, Feetech, mani/testa) | **RS-485 / Serial** | `devices/drivers/serial/` | Daisy-chain a 1–4 Mbps, lettura posizione e corrente |
| Sensori tattili / finecorsa / pulsante fisico E-Stop | **GPIO / I2C / SPI** | `devices/drivers/gpio/` | E-Stop hardware deve togliere alimentazione ai driver indipendentemente dal software |
| Telecamere RGB-D (RealSense, OAK-D, stereo) e microfoni | **USB 3 / MIPI** | `devices/drivers/usb/` | Flusso frame pubblicato su `senses/vision/*` |
| Telecamere di casa, LiDAR Ethernet, bridge ROS 2 | **Rete / ONVIF / ROS 2** | `devices/drivers/network/` | I dispositivi di casa si collegano in `habitat/`, non in `embodiment/` |

---

## 4. Sicurezza fisica inviolabile (`SafetyGuard` + E-Stop)

Nessun modello LLM, nessuna skill e nessun algoritmo scaricato dal Nuxiva Store può mai superare i limiti fisici del robot:

1. **Validazione di ogni comando giunto**:
   ```python
   from embodiment_safety import safety_guard
   cmd = safety_guard.validate_joint_command(
       "left_arm_shoulder",
       position_rad=0.6,
       velocity_rad_s=1.0,
       torque_nm=12.0,
   )
   ```
   Se posizione, velocità o coppia superano i limiti dell'URDF (o di `[safety]`), viene sollevata `SafetyViolation` e il comando viene bloccato.
2. **E-Stop persistente (API porta 8080)**:
   - Attivazione immediata: `POST /api/anatomy/estop` con `{"engaged": true, "reason": "ostacolo"}`
   - Stato corpo + giunti: `GET /api/anatomy/embodiment`
   - Ripristino manuale da operatore: `POST /api/anatomy/estop` con `{"engaged": false}`
   - Lo stato di E-Stop viene salvato su disco (`STATE_DIR/estop.json`) così sopravvive anche a un riavvio improvviso del computer di bordo.
3. **Sicurezza hardware obbligatoria**: affianca sempre un pulsante fisico NC (Normally Closed) che interrompe la linea di potenza (STO — *Safe Torque Off*) dei motori di braccia e gambe.

---

## 5. Creare, firmare e installare algoritmi per il robot (`.nxpkg`)

Ogni parte del robot ha slot dedicati dove chiunque può installare motori alternativi (es. cinematica inversa, camminata bipede, presa con le mani, riconoscimento gesti, SLAM):

- `senses.vision.gesture` — riconoscimento gesti delle mani
- `senses.vision.depth` / `senses.vision.slam` — profondità e mappatura 3D
- `senses.touch.tactile` — forza di presa e contatto
- `senses.proprioception.imu` — equilibrio, inclinazione e accelerometro
- `action.manipulation.control` — cinematica inversa (IK) e presa di braccia/mani
- `action.locomotion.navigation` — camminata bipede/quadrupede o navigazione su ruote

### Flusso completo con l'SDK `scripts/nuxiva_algo.py`

```bash
# 1. Genera la tua chiave Ed25519 da sviluppatore (una sola volta)
python3 scripts/nuxiva_algo.py keygen --out ./my_keys

# 2. Crea un algoritmo (es. camminata o manipolazione)
python3 scripts/nuxiva_algo.py init action.locomotion.navigation bipedal_gait_v1 --author "Nunzio" --out ./dev

# 3. Implementa la logica dentro ./dev/bipedal_gait_v1/payload/algo.py
#    e verifica permessi e contratti con il test automatico
python3 scripts/nuxiva_algo.py test ./dev/bipedal_gait_v1

# 4. Impacchetta e firma in formato portabile .nxpkg
python3 scripts/nuxiva_algo.py pack ./dev/bipedal_gait_v1 \
  --key ./my_keys/author_private.pem \
  --out ./bipedal_gait_v1.nxpkg

# 5. Verifica firma Ed25519 e checksum SHA-256
python3 scripts/nuxiva_algo.py verify ./bipedal_gait_v1.nxpkg --require-signature

# 6. Installa sul robot (oppure carica il file .nxpkg dalla pagina 8080!)
python3 scripts/nuxiva_algo.py install ./bipedal_gait_v1.nxpkg --require-signature
```

### Protezioni automatiche in esecuzione
- **Permessi minimi**: un algoritmo di `senses.*` non può mai dichiarare `actuators = true` né accedere al filesystem dell'host.
- **Audit AST + timeout**: codice malevolo (`subprocess`, `eval`, rete non dichiarata) viene bloccato prima di girare.
- **Fallback automatico**: se l'algoritmo scelto va in errore o supera la latenza massima, `AnatomyDispatcher` ripristina istantaneamente il motore predefinito senza far cadere o bloccare il robot.

---

## 6. Collegare il robot alla casa (`habitat/`)

Un robot che vive in casa vede sia con i propri occhi (`embodiment`) sia con le telecamere della casa (`habitat`). Dichiara i dispositivi esterni in `habitat/homes/<casa>/bindings.toml`:

```toml
[[device]]
id = "cam_living_room"
class = "cameras"
driver = "network/onvif"
room = "living_room"
owner = "home"
pose = [2.5, 0.0, 2.4]
```

`mind/world_model/spatial` fonde la posizione del robot con quella delle telecamere di casa nella stessa mappa 3D, mantenendo regole di consenso e sicurezza separate tra "il mio corpo" e "la casa".

---

## 7. Auto-Fit Hardware e gestione dalla porta 8080

Su qualsiasi computer di bordo (Raspberry Pi, NVIDIA Jetson Orin, mini-PC x86_64):
1. Apri il pannello **http://<ip-robot>:8080** → **Algoritmi** → **Selettore Moduli**.
2. Premi **Auto-Fit Hardware**: Nuxiva misura CPU, RAM e GPU e seleziona automaticamente il profilo adatto (`low_power` per schede con <= 4 GB RAM, `default` per PC standard, `max_quality` per workstation/Jetson con GPU).
3. Premi **Installa .nxpkg** per caricare nuovi motori scaricati dallo Store o compilati da te.
4. Premi **Testa** su qualsiasi motore per eseguire i vettori di conformità e verificare latenza e stabilità prima di attivarlo sul robot reale.

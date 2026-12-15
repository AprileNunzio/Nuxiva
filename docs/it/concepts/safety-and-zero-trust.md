[🇬🇧 English](../../en/concepts/safety-and-zero-trust.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/concepts/safety-and-zero-trust.md) · [🇪🇸 Español](../../es/concepts/safety-and-zero-trust.md)

# Sicurezza Deterministica e Architettura Zero-Trust

## 1. Spiegato semplice (per tutti)
Un modello AI a volte può sbagliare — per esempio chiedere a un braccio robotico di piegarsi al contrario o troppo forte!
In Nuxiva **l'AI non tocca mai direttamente i motori**. Ogni comando passa attraverso una **Guardia di Sicurezza** inflessibile e un pulsante **E-Stop (Arresto di Emergenza)** persistente che protegge persone e oggetti in ogni circostanza.

## 2. Quattro livelli di protezione
1. **SafetyGuard URDF (`embodiment_safety.py`)**: controlla ogni giunto `[lower, upper]`, velocità `rad/s` e coppia `Nm` prima di inviare un singolo byte al robot.
2. **E-Stop persistente**: salvato su disco — nessun comando può muovere il robot finché un operatore autorizzato non lo sblocca.
3. **Riflessi vitali (`node_vitals.py`)**: bloccano automaticamente i task pesanti se batteria ≤ 15% (in scarica) o temperatura ≥ 80 °C.
4. **Mesh Zero-Trust & DNS Shield**: chiavi Ed25519 per ogni nodo, permessi granulari (`actuators.bounded`) e protezione DNS con liste CERT Polska.

## 3. Specifica tecnica e scientifica
- **Invariante formale**: `∀ comando c: attua(c) ⇒ ¬estop ∧ (lower_i ≤ q_i ≤ upper_i) ∧ (|q̇_i| ≤ v_max) ∧ (|τ_i| ≤ τ_max) ∧ ¬reflex.block_heavy_tasks`.
- **Audit immutabile**: ogni enrol, revoca, calibrazione, violazione di sicurezza ed esecuzione è registrata nel `MeshStateLedger` concatenato SHA-256.

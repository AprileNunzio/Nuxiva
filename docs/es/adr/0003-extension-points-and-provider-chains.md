[🇬🇧 English](../../en/adr/0003-extension-points-and-provider-chains.md) · [🇮🇹 Italiano](../../it/adr/0003-extension-points-and-provider-chains.md) · [🇫🇷 Français](../../fr/adr/0003-extension-points-and-provider-chains.md) · **[🇪🇸 Español]**

# ADR-0003: Puntos de extensión, cadenas de proveedores y repositorios externos

- **Estado**: Aceptado, pasos 1-4 implementados · **Fecha**: 2026-12-16

## 1. En palabras simples (para todos)
Cada parte de Nuxiva que se puede hacer de más de una manera (un widget, una fuente de datos, una herramienta, un agente, un método de razonamiento, un algoritmo como el reconocimiento de matrículas) pasa a ser un **slot**. Cada slot contiene una lista ordenada de **proveedores**: primero el predeterminado y después todos los de respaldo que quieras. Gestionas las listas desde la página de administración en el puerto `8080`. Cualquiera puede publicar sus proveedores en un repositorio externo y tú puedes instalarlos bajo tu propio riesgo. Nuxiva funciona por completo por sí solo, sin ningún repositorio.

## 2. Decisión
- **Un solo concepto**: el punto de extensión (slot) con un contrato tipado de entrada y salida. Los slots anatómicos existentes pasan a ser el primer tipo de slot.
- **Un solo formato de paquete**: una carpeta con manifiesto (`manifest.toml`), distribuible como archivo `.nxpkg` firmado o instalable desde una release de GitHub identificada por una etiqueta **y** un hash de commit verificado.
- **Cadenas de proveedores**: cada slot guarda una cadena ordenada (predeterminado, respaldo 1..N). El dispatcher la recorre ante error, tiempo agotado o salida rechazada y registra estadísticas por proveedor. Hoy solo recurre a un único predeterminado.
- **Repositorios externos**: un repositorio publica un índice firmado (paquetes, versiones, hashes, firmantes). Nuxiva lo descarga, lo verifica y lo guarda en caché. El usuario instala, configura y ordena proveedores desde la `8080`.
- **Configuración desde la `8080`**: elección de proveedor por slot, parámetros, API adicionales y cambio de proveedor. Las claves API solo se guardan en la bóveda cifrada.

## 3. Estado actual del código
- Slots anatómicos con algoritmo activo y predeterminado: `installer_wizard/backend/anatomy_scanner.py`; selección, perfiles, Auto-Fit y pruebas de conformidad en `anatomy_api.py`.
- Respaldo de un solo nivel con tiempo límite: `anatomy_dispatcher.py`.
- Verificación `.nxpkg` (sumas de comprobación, firma Ed25519, huella del firmante, permisos declarados, rutas seguras, instalación atómica): `nxpkg.py`.
- Repositorios de la Store (URL, estado activo, lista de paquetes en caché): `agenti/infrastruttura/store/repositories.py`.
- Widgets, agentes y skills tienen su propio descubrimiento (por ejemplo `widget/<id>/widget.json`) fuera del modelo de slots.

## 4. Carencias
1. Solo los algoritmos anatómicos son sustituibles. Widgets, fuentes, herramientas, agentes y razonamientos no tienen slot ni cadena de respaldo.
2. El respaldo tiene un solo nivel.
3. Los repositorios no son un índice remoto verificado: faltan índice firmado, versiones y actualizaciones.
4. No hay decisión de confianza para autores ni distinción entre paquetes oficiales, de confianza y no fiables en el flujo de instalación.
5. Los permisos de red cubren solo los algoritmos; widgets y fuentes no declaran hosts.
6. No hay un lugar único para la configuración y las credenciales de los proveedores.

## 5. Modelo de seguridad
**Principios**: denegar por defecto, mínimo privilegio, todo artefacto externo verificado antes de usarse, cada cambio registrado en el libro mayor de la malla; las leyes inmutables y los controles de seguridad nunca pueden ser eludidos por un paquete ni por el usuario.

### 5.1 Niveles de confianza
| Nivel | Significado | Flujo de instalación |
| :--- | :--- | :--- |
| Oficial | Firmado con la clave de Nuxiva incluida en el sistema | Normal |
| Autor de confianza | Firmado con una clave que el administrador aprobó explícitamente (huella visible) | Revisión de permisos |
| No fiable | Sin firma o firmante desconocido | Aviso de riesgo explícito, confirmación escrita, desactivado por defecto |

### 5.2 Amenazas y contramedidas
| Amenaza | Contramedida | Cubierto hoy |
| :--- | :--- | :--- |
| Paquete malicioso o manipulado (cadena de suministro) | Sumas SHA-256 obligatorias, firma Ed25519 comprobada contra una lista de firmantes de confianza, hash de commit fijado en instalaciones de GitHub, sin actualización automática sin revisión | Sumas, firma y rutas sí; la lista de firmantes no se aplica en el endpoint de instalación |
| Repositorio malicioso | Índice firmado, interruptor por repositorio, límites de tamaño y número, sin ejecución al descargar el índice | Parcial |
| SSRF y salida de red sin control | Resolver y validar la IP de destino tras el DNS, rechazar loopback, redes privadas, enlace local y metadatos, sin redirecciones a otros hosts, lista de hosts permitidos por proveedor mediante el proxy de salida en Rust | Solo dos hosts de metadatos bloqueados |
| Escalada de privilegios desde la `8080` | Comprobación del rol admin más permiso granular para instalaciones y cambios de proveedor, reautenticación para acciones de riesgo, entrada en el libro mayor por cada cambio | Comprobación admin, cabecera CSRF y libro mayor sí; sin reautenticación |
| Autenticación débil y CSRF | Cookie de sesión `HttpOnly`, `SameSite`, `Secure`; cabecera personalizada en cada cambio de estado; comprobación de Origin; limitación de intentos y bloqueo | Atributos de la cookie y cabecera sí; comprobación de Origin solo en rutas de configuración |
| Fuga de secretos y claves API | Cifrado en la bóveda, nunca en registros, nunca devueltas al navegador, nunca pasadas a proveedores no fiables salvo al propietario | La bóveda existe; gestión de claves por proveedor por definir |
| Retroceso y degradación | La versión debe aumentar salvo confirmación del admin, versión anterior conservada para volver con un clic, índice firmado con versión mínima | Sin comprobación de versión; copia de seguridad borrada justo tras instalar |
| Denegación de servicio | Límites de tamaño comprimido y descomprimido, límite de ficheros, tiempo límite por proveedor, límites de CPU y memoria, tope de concurrencia, cortacircuitos tras fallos repetidos | Límite comprimido y tiempo límite; sin límite descomprimido, los hilos agotados siguen ejecutándose |
| Ejecución de código en el servidor | El código de terceros se ejecuta en un proceso aparte con sandbox (gVisor/Firecracker), nunca en el proceso del supervisor | Solo auditoría estática AST, el código se ejecuta en el proceso |
| Actuadores físicos | Los paquetes no pueden manejar actuadores en los dominios senses, mind e immune; los proveedores con actuadores requieren aprobación explícita aparte | Regla por dominio presente |

### 5.3 Debilidades ya presentes en el código (solo lista, no se ha cambiado nada)
1. `POST /api/anatomy/algorithms/install` llama a `install_nxpkg` sin lista de firmantes de confianza y sin exigir firma: los paquetes sin firmar se instalan, y un paquete firmado con cualquier clave incluida en el archivo se considera de confianza.
2. El Python de terceros se ejecuta en el proceso del supervisor (`exec_module`) tras una simple comprobación estática AST. La comprobación es eludible (por ejemplo acceso por atributo a builtins o `importlib`) y el código a nivel de módulo se ejecuta antes de que se aplique el tiempo límite.
3. Un algoritmo agotado sigue ejecutándose en su hilo, así que llamadas repetidas pueden agotar los cuatro workers.
4. La validación de la URL del repositorio acepta `http` y `file` y solo bloquea dos hosts de metadatos. Loopback, redes privadas, DNS rebinding y redirecciones no se tratan, y la lista de paquetes se acepta desde el cuerpo de la petición del cliente.
5. La extracción comprueba el tamaño de la subida comprimida pero no el descomprimido ni el número de ficheros (zip bomb).
6. Reinstalar un paquete sobrescribe la versión anterior sin comparar versiones, y la copia de seguridad se elimina enseguida.
7. La comprobación de Origin se aplica en rutas de configuración pero no en `require_admin`, que se apoya solo en `SameSite=Lax` y la cabecera personalizada.
8. Las instalaciones se escriben en el libro mayor, pero no se pide reautenticación antes de instalar código.

## 6. Orden de implementación
1. Aprobar este manifiesto y el contrato de slot (este documento).
2. Cadenas de proveedores de varios niveles en el dispatcher y en el estado de usuario guardado.
3. Página Proveedores de la `8080`: orden de predeterminado y respaldo para los slots existentes, ANPR incluido.
4. Índice de repositorio firmado, versiones, pantalla de confianza de firmantes, instalación desde release de GitHub con hash de commit.
5. Permisos de red por proveedor mediante el proxy de salida (desbloquea los widgets de polen y transporte de la issue #76).
6. Ejecución en proceso aparte con sandbox para código de terceros y corrección de los puntos de la sección 5.3.
7. Migrar widgets, fuentes, herramientas, agentes y razonamientos bajo slots, un área cada vez.

[🇬🇧 English](../../en/guides/build-nxpkg-algorithm.md) · [🇮🇹 Italiano](../../it/guides/build-nxpkg-algorithm.md) · [🇫🇷 Français](../../fr/guides/build-nxpkg-algorithm.md) · **[🇪🇸 Español]**

# Crear y firmar paquetes de algoritmos `.nxpkg`

## 1. En palabras simples (para todos)
Los paquetes `.nxpkg` son como **bloques LEGO seguros para la inteligencia**. Si un algoritmo falla, Nuxiva vuelve al instante al núcleo nativo en Rust sin detener el robot.

## 2. Guía práctica
1. Declara un slot anatómico (p. ej. `senses.vision.gesture`) y permisos mínimos en `manifest.json`.
2. Ejecuta los tests de contrato, firma con tu clave Ed25519 e instala desde el puerto `8080` con **Auto-Fit** de hardware.

## 3. Especificación técnica y científica
- **Sandbox**: bloqueo estático y en ejecución de imports prohibidos (`subprocess`, disco directo).
- **Respaldo determinista**: retorno automático al núcleo nativo en Rust (`nuxiva_gesture_core`).

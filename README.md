# NexyLauncher 2.0

[![Última versión](https://img.shields.io/github/v/release/Nexysito/nexy-launcher?label=descarga&color=4c9be8)](https://github.com/Nexysito/nexy-launcher/releases/latest)
[![Licencia](https://img.shields.io/github/license/Nexysito/nexy-launcher?color=4c9be8)](LICENSE)

Launcher de escritorio para **Minecraft: Java Edition** con **cuentas offline y cuentas Microsoft**, reescrito desde cero en **Rust** con una interfaz nativa **egui/eframe**. Instancias aisladas, cargadores de mods, mods de Modrinth y CurseForge, servidores, servidores locales, contenido local, copias de mundos y un asistente de IA.

**[Descargar NexyLauncher 2.0 para Windows](https://github.com/Nexysito/nexy-launcher/releases/latest)**

> Proyecto independiente. No está afiliado a Mojang Studios ni a Microsoft. Minecraft es una marca de Mojang Studios.

---

## Novedades de la 2.0

- **Nativo y ligero**: ya no usa Electron. Un único `.exe` de unos 10 MB, sin Node.js ni runtime web, con arranque inmediato y mucho menos consumo de memoria.
- **Tu carpeta de datos, donde quieras**: en **Ajustes → Directorio de datos** puedes elegir cualquier carpeta y copiar allí tus datos. La ubicación se guarda en `%APPDATA%\NexyLauncher\data-location.txt`, fuera de la carpeta de datos, así que **se conserva al actualizar o desinstalar**.
- **Instalador por usuario**: instala en `%LOCALAPPDATA%\NexyLauncher` sin permisos de administrador, con accesos directos en el escritorio y el menú Inicio, y desinstalador propio.
- **Interfaz renovada**: ventana con icono propio, fondo panorama, barra lateral, panel de Inicio con resumen y notificaciones no bloqueantes.
- **Detección de actualizaciones** desde GitHub Releases.

## Características

- **Cuentas offline**: varios perfiles, cambio instantáneo y UUID v3 correcto (`OfflinePlayer:<nombre>`).
- **Cuentas Microsoft**: inicio de sesión con código de dispositivo, sin crear aplicaciones en Azure. Los tokens viven solo en memoria y la sesión se renueva antes de caducar.
- **Instancias aisladas**: cada instancia tiene su versión, cargador, mods, mundos, recursos y ajustes en su propia carpeta. Vista de detalle con carátula, mods y acciones.
- **Versiones y cargadores**: catálogo oficial de Mojang con snapshots opcionales y soporte de Vanilla, Fabric, Forge, NeoForge y Quilt. Lo que falte se instala automáticamente al pulsar **Jugar**.
- **Mods integrados**: búsqueda e instalación desde Modrinth (sin cuenta) o CurseForge (API key opcional), con filtros por versión y cargador, ficha del mod, galería y dependencias automáticas. Activación/desactivación moviendo archivos y gestor de arrastrar y soltar.
- **Modpacks**: importa `.mrpack` y ZIP de CurseForge, exporta instancias como `.mrpack` o ZIP.
- **Actualizador de mods**: consulta Modrinth con la versión y el cargador de la instancia y actualiza uno o todos conservando el estado.
- **Contenido local**: mundos (con copias ZIP y restauración), resource packs, shaders y capturas desde la página **Contenido**.
- **Conexión rápida a servidores**: guarda servidores, muestra estado, latencia, jugadores y MOTD por Server List Ping, y entra directamente con `--quickPlayMultiplayer` o `--server`.
- **Servidores locales**: crea un servidor Vanilla, prepara EULA y `server.properties`, y arráncalo o envíale comandos desde el launcher.
- **Java automático**: descarga el JRE de Adoptium adecuado en la carpeta de datos y lo asigna a cada versión.
- **Copias de mundos e historial**: copias incrementales antes de lanzar e historial de sesiones con duración y código de salida.
- **Análisis de crashes y asistente de IA**: detecta causas habituales (memoria, dependencias, mixins, Java, permisos, red…) y permite consultar un asistente con tu propia API key.
- **Compartir registros**: consola integrada y subida del log a mclo.gs.
- **Ajustes completos**: memoria, resolución, pantalla completa, Java por versión, argumentos, minimizar al lanzar, snapshots, proveedor de mods, idioma (ES/EN), temas y ubicación de datos.

## Dónde se guardan los datos

| Qué | Dónde |
| --- | --- |
| Programa | `%LOCALAPPDATA%\NexyLauncher` |
| Datos por defecto | `%APPDATA%\NexyLauncher` |
| Datos personalizados | La carpeta que elijas en Ajustes |
| Puntero de ubicación | `%APPDATA%\NexyLauncher\data-location.txt` |

Orden de resolución de la carpeta de datos:

1. Variable de entorno `NEXY_USER_DATA`.
2. La carpeta elegida en Ajustes (archivo puntero).
3. Carpeta portable `data/` junto al ejecutable o al directorio actual.
4. `%APPDATA%\NexyLauncher`.

El instalador y el desinstalador solo tocan la carpeta de instalación, nunca la de datos.

## Requisitos

- **Windows 10/11** de 64 bits (probado). Linux y macOS pueden compilar, pero el launcher está validado en Windows.
- **Java** para ejecutar Minecraft. NexyLauncher lee el requisito real de cada versión y elige o descarga el Java adecuado.
- Conexión a internet la primera vez que se descarga una versión, un cargador, librerías o recursos.
- Una copia legítima de Minecraft: Java Edition. Este launcher no incluye ni distribuye el juego.

## Compilar desde el código fuente

Herramientas necesarias:

- [Rust](https://rustup.rs) estable (edition 2021).
- Un compilador de C para Windows: MSVC o MinGW-w64 (`gcc`/`g++`).
- Inno Setup 6 solo si quieres generar el instalador.

```bash
cargo build --release -p nexy-app
```

El ejecutable queda en `target/release/nexy-launcher.exe`.

Para el instalador, compila primero el `.exe` en la raíz del proyecto y ejecuta:

```bash
ISCC.exe installer/NexyLauncher.iss
```

El instalador se genera en `dist/NexyLauncher-Setup.exe`.

## Estructura del proyecto

```
crates/
  nexy-app        Punto de entrada, ventana e icono
  nexy-ui         Interfaz egui, páginas, widgets, temas e i18n
  nexy-core       Modelos, ajustes, instancias y carpeta de datos
  nexy-minecraft  Versiones, librerías, Java, lanzamiento y backups
  nexy-mods       Modrinth, CurseForge y escaneo de mods
  nexy-accounts   Autenticación Microsoft y perfiles offline
  nexy-servers    Estado de servidores y servidores locales
  nexy-settings   Rutas, almacenamiento y preferencias
installer/        Script de Inno Setup
```

## Licencia

MIT. Consulta [LICENSE](LICENSE).

# MeshAIX

[English](README.md)

App de escritorio para crear modelos 3D para videojuegos hablando con un agente de IA. Tiene motor de geometría propio, escrito en Rust, y funciona en Linux, Windows y macOS.

![El editor con un cofre del tesoro de diez piezas](docs/screenshot.png)

**Todavía está en desarrollo.** Se puede conectar un modelo, pedirle un modelo 3D en el chat, cambiar las piezas a mano, abrir los ejemplos, y guardar y abrir proyectos. Todavía se está midiendo qué tan bien arma el agente. El plan está en [SPEC.md](SPEC.md).

## Instalación

Todavía no hay instaladores, así que hay que compilarla. Hace falta:

- [Rust](https://rustup.rs) 1.98 y [Bun](https://bun.sh) 1.4.
- Las [bibliotecas del sistema que pide Tauri](https://v2.tauri.app/start/prerequisites/).

```bash
bun install
bun run tauri build --no-bundle
./target/release/meshaix
```

Para trabajar en el código, `bun run tauri dev` abre la app y la actualiza con cada cambio.

## Primer modelo

1. Abrí el menú que está junto al nombre del proyecto y elegí un ejemplo.
2. Hacé clic en una pieza, en el visor o en la lista.
3. Arrastrá sus flechas para moverla, o cambiá su color y su tamaño en el panel de la derecha.
4. Guardá el proyecto con Ctrl+S. Desde ahí, cada cambio se guarda solo.

## Documentación

Está en inglés:

- [Arquitectura](docs/architecture.md): los módulos y los formatos de archivo.
- [Proveedores](docs/providers.md): cómo conectar un modelo y cómo medirlo.
- [Diseño](docs/design/README.md): cómo se ve y se comporta la interfaz.
- [Decisiones](docs/decisions): qué se eligió y por qué.

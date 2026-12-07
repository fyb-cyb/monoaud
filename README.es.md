<p align="center">
  <img src="logo.png" alt="MonoAud" width="520" />
</p>

# MonoAud

> Convierte el audio de la pestaña actual de Chrome a **mono**. Escrito en Rust y compilado a WebAssembly. Código abierto.

[English](README.md) · [简体中文](README.zh-CN.md) · [हिन्दी](README.hi.md) · **Español** · [العربية](README.ar.md) · [Français](README.fr.md) · [বাংলা](README.bn.md) · [Português (Brasil)](README.pt-BR.md) · [Русский](README.ru.md) · [Bahasa Indonesia](README.id.md) · [Türkçe](README.tr.md)

**Estado:** ✅ funciones principales implementadas y empaquetadas en `dist/`. Listo para cargar como extensión descomprimida en Chrome; consulta [docs/TASKS.md](docs/TASKS.md).

## ¿Por qué?
- Pérdida auditiva en un oído
- Uso de un solo auricular
- Estéreo mal mezclado (por ejemplo, instrumentos o voces panoramizados hacia un solo lado)

Windows y macOS ofrecen un ajuste mono para todo el sistema. MonoAud lo hace **por pestaña**.

## Características
- Modo mono en un clic para la pestaña actual (compatible con varias pestañas a la vez)
- Modos: promedio, potencia igual, solo izquierdo, solo derecho
- Controles de balance, volumen (hasta 200%) y limitador suave
- Conversión de sonido envolvente 5.1 / 7.1 (ITU-R BS.775)
- Atajo de teclado `Alt+Shift+M`
- Localización en 11 idiomas con soporte RTL (`en`, `zh_CN`, `hi`, `es`, `ar`, `fr`, `bn`, `pt_BR`, `ru`, `id`, `tr`)
- Sin recopilación de datos, sin acceso a la red, sin permisos de host

## Compilar desde el código fuente
Requisitos: [Rust](https://rustup.rs), el target `wasm32-unknown-unknown` y `wasm-bindgen-cli`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli   # la versión debe coincidir con Cargo.lock
cargo xtask build
```

Luego abre `chrome://extensions`, activa el **Modo de desarrollador**, haz clic en **Cargar descomprimida** y selecciona la carpeta `dist/`.

## Cómo funciona
`chrome.tabCapture` → documento offscreen → `AudioWorklet` ejecutando DSP en Rust → altavoces.
Más detalles en [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Privacidad y soporte
- **Privacidad:** MonoAud procesa el audio de forma 100% local, sin recopilar datos ni realizar solicitudes de red; consulta [PRIVACY.md](PRIVACY.md).
- **Soporte y errores:** Abre un issue en [GitHub Issues](https://github.com/fyb-cyb/monoaud/issues).

## Contribuir
Consulta [CONTRIBUTING.md](CONTRIBUTING.md) y [AGENTS.md](AGENTS.md).

## Licencia
Distribuido bajo la [Licencia MIT](LICENSE).

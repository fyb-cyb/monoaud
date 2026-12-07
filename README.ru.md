<p align="center">
  <img src="logo.png" alt="MonoAud" width="520" />
</p>

# MonoAud

> Преобразуйте звук текущей вкладки Chrome в **моно**. Написано на Rust, скомпилировано в WebAssembly. Открытый исходный код.

[English](README.md) · [简体中文](README.zh-CN.md) · [हिन्दी](README.hi.md) · [Español](README.es.md) · [العربية](README.ar.md) · [Français](README.fr.md) · [বাংলা](README.bn.md) · [Português (Brasil)](README.pt-BR.md) · **Русский** · [Bahasa Indonesia](README.id.md) · [Türkçe](README.tr.md)

**Статус:** ✅ основные функции реализованы и собраны в `dist/`. Готово к загрузке в Chrome в режиме разработчика; см. [docs/TASKS.md](docs/TASKS.md).

## Зачем?
- Снижение слуха на одно ухо
- Прослушивание в одном наушнике
- Неудачное стереосведение (например, инструменты или голос звучат только с одной стороны)

В Windows и macOS моно включается для всей системы сразу. MonoAud делает это **отдельно для каждой вкладки**.

## Возможности
- Переключение моно в один клик для текущей вкладки (поддержка нескольких вкладок одновременно)
- Режимы: среднее, равная мощность, только левый, только правый
- Регулировка баланса, усиление громкости (до 200%) и мягкий лимитер
- Сведение объёмного звука 5.1 / 7.1 (ITU-R BS.775)
- Горячая клавиша `Alt+Shift+M`
- Локализация на 11 языков с поддержкой RTL (`en`, `zh_CN`, `hi`, `es`, `ar`, `fr`, `bn`, `pt_BR`, `ru`, `id`, `tr`)
- Никакого сбора данных, сетевых запросов и разрешений для сайтов

## Сборка из исходников
Требования: [Rust](https://rustup.rs), целевая платформа `wasm32-unknown-unknown` и `wasm-bindgen-cli`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli   # версия должна совпадать с Cargo.lock
cargo xtask build
```

Затем откройте `chrome://extensions`, включите **Режим разработчика**, нажмите **Загрузить распакованное расширение** и выберите папку `dist/`.

## Как это работает
`chrome.tabCapture` → offscreen-документ → `AudioWorklet` с DSP на Rust → динамики.
Подробности в [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Приватность и поддержка
- **Приватность:** MonoAud обрабатывает звук на 100% локально, без сбора данных и сетевых запросов — см. [PRIVACY.md](PRIVACY.md).
- **Поддержка и ошибки:** Создайте обращение в [GitHub Issues](https://github.com/fyb-cyb/monoaud/issues).

## Участие в разработке
См. [CONTRIBUTING.md](CONTRIBUTING.md) и [AGENTS.md](AGENTS.md).

## Лицензия
Распространяется под [лицензией MIT](LICENSE).

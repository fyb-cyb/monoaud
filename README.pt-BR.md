<p align="center">
  <img src="logo.png" alt="MonoAud" width="520" />
</p>

# MonoAud

> Converta o áudio da aba atual do Chrome para **mono**. Escrito em Rust, compilado para WebAssembly. Código aberto.

[English](README.md) · [简体中文](README.zh-CN.md) · [हिन्दी](README.hi.md) · [Español](README.es.md) · [العربية](README.ar.md) · [Français](README.fr.md) · [বাংলা](README.bn.md) · **Português (Brasil)** · [Русский](README.ru.md) · [Bahasa Indonesia](README.id.md) · [Türkçe](README.tr.md)

**Status:** ✅ recursos principais implementados e empacotados em `dist/`. Pronto para carregar sem pacote no Chrome; veja [docs/TASKS.md](docs/TASKS.md).

## Por quê?
- Perda auditiva em um ouvido
- Uso de apenas um fone de ouvido
- Áudio estéreo mal mixado (por exemplo, instrumentos ou vozes apenas de um lado)

O Windows e o macOS possuem uma opção de áudio mono para todo o sistema. O MonoAud faz isso **por aba**.

## Recursos
- Mono em um clique para a aba atual (suporta várias abas simultaneamente)
- Modos: média, potência igual, só esquerdo, só direito
- Controles de balanço, volume (até 200%) e limitador suave
- Downmix surround 5.1 / 7.1 (ITU-R BS.775)
- Atalho de teclado `Alt+Shift+M`
- Localização em 11 idiomas com suporte RTL (`en`, `zh_CN`, `hi`, `es`, `ar`, `fr`, `bn`, `pt_BR`, `ru`, `id`, `tr`)
- Sem coleta de dados, sem acesso à rede, sem permissões de sites

## Compilar a partir do código-fonte
Requisitos: [Rust](https://rustup.rs), o target `wasm32-unknown-unknown` e `wasm-bindgen-cli`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli   # a versão deve corresponder ao Cargo.lock
cargo xtask build
```

Em seguida, abra `chrome://extensions`, ative o **Modo do desenvolvedor**, clique em **Carregar sem compactação** e selecione a pasta `dist/`.

## Como funciona
`chrome.tabCapture` → documento offscreen → `AudioWorklet` executando DSP em Rust → alto-falantes.
Detalhes em [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Privacidade e suporte
- **Privacidade:** O MonoAud processa áudio 100% localmente, com zero coleta de dados ou requisições de rede — veja [PRIVACY.md](PRIVACY.md).
- **Suporte e bugs:** Abra uma issue em [GitHub Issues](https://github.com/fyb-cyb/monoaud/issues).

## Contribuindo
Veja [CONTRIBUTING.md](CONTRIBUTING.md) e [AGENTS.md](AGENTS.md).

## Licença
Licenciado sob a [Licença MIT](LICENSE).

<p align="center">
  <img src="logo.png" alt="MonoAud" width="520" />
</p>

# MonoAud

> Convertissez l'audio de l'onglet Chrome actif en **mono**. Écrit en Rust, compilé en WebAssembly. Open source.

[English](README.md) · [简体中文](README.zh-CN.md) · [हिन्दी](README.hi.md) · [Español](README.es.md) · [العربية](README.ar.md) · **Français** · [বাংলা](README.bn.md) · [Português (Brasil)](README.pt-BR.md) · [Русский](README.ru.md) · [Bahasa Indonesia](README.id.md) · [Türkçe](README.tr.md)

**Statut :** ✅ fonctionnalités principales implémentées et empaquetées dans `dist/`. Prêt à être chargé en extension non empaquetée dans Chrome ; voir [docs/TASKS.md](docs/TASKS.md).

## Pourquoi ?
- Perte auditive d'une oreille
- Utilisation d'un seul écouteur
- Stéréo mal mixée (ex. : instruments ou voix panoramiqués d'un seul côté)

Windows et macOS proposent un mode mono à l'échelle du système. MonoAud le fait **par onglet**.

## Fonctionnalités
- Mode mono en un clic pour l'onglet actif (prend en charge plusieurs onglets simultanément)
- Modes : moyenne, puissance égale, gauche seul, droite seul
- Contrôles de balance, volume (jusqu'à 200 %) et limiteur doux
- Downmix surround 5.1 / 7.1 (ITU-R BS.775)
- Raccourci clavier `Alt+Shift+M`
- Localisation en 11 langues avec prise en charge RTL (`en`, `zh_CN`, `hi`, `es`, `ar`, `fr`, `bn`, `pt_BR`, `ru`, `id`, `tr`)
- Aucune collecte de données, aucun accès réseau, aucune permission d'accès aux sites

## Compiler depuis les sources
Prérequis : [Rust](https://rustup.rs), la cible `wasm32-unknown-unknown` et `wasm-bindgen-cli`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli   # la version doit correspondre à Cargo.lock
cargo xtask build
```

Ouvrez ensuite `chrome://extensions`, activez le **Mode développeur**, cliquez sur **Charger l'extension non empaquetée** et sélectionnez le dossier `dist/`.

## Fonctionnement
`chrome.tabCapture` → document offscreen → `AudioWorklet` exécutant le DSP Rust → haut-parleurs.
Détails dans [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Confidentialité et assistance
- **Confidentialité :** MonoAud traite l'audio 100 % localement sans aucune collecte de données ni requête réseau — voir [PRIVACY.md](PRIVACY.md).
- **Assistance et bugs :** Ouvrez un ticket sur [GitHub Issues](https://github.com/fyb-cyb/monoaud/issues).

## Contribuer
Voir [CONTRIBUTING.md](CONTRIBUTING.md) et [AGENTS.md](AGENTS.md).

## Licence
Distribué sous [licence MIT](LICENSE).

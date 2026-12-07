<p align="center">
  <img src="logo.png" alt="MonoAud" width="520" />
</p>

# MonoAud

> 将当前 Chrome 标签页的音频实时转换为**单声道**。使用 Rust 编写并编译为 WebAssembly，完全开源。

[English](README.md) · **简体中文** · [हिन्दी](README.hi.md) · [Español](README.es.md) · [العربية](README.ar.md) · [Français](README.fr.md) · [বাংলা](README.bn.md) · [Português (Brasil)](README.pt-BR.md) · [Русский](README.ru.md) · [Bahasa Indonesia](README.id.md) · [Türkçe](README.tr.md)

**状态：** ✅ 核心功能已实现并打包至 `dist/`，可直接以未打包扩展加载到 Chrome；详见 [docs/TASKS.md](docs/TASKS.md)。

## 为什么需要 MonoAud？
- 单侧听力受损或单耳听觉差异
- 仅佩戴一只耳机收听
- 混音失衡的立体声音频（例如乐器或人声完全偏向一侧）

Windows/macOS 仅提供系统全局单声道开关，而 MonoAud 可以**按标签页独立控制**。

## 功能特性
- 一键将当前标签页转为单声道（支持同时在多个标签页中运行）
- 混音模式：平均值、等功率、仅左声道、仅右声道
- 声道平衡、音量增强（最高 200%）与柔声限幅器（Soft Limiter）
- 支持 5.1 / 7.1 环绕声下混（ITU-R BS.775 标准）
- 快捷键 `Alt+Shift+M` 快速切换
- 支持 11 种语言界面及 RTL 布局（`en`, `zh_CN`, `hi`, `es`, `ar`, `fr`, `bn`, `pt_BR`, `ru`, `id`, `tr`）
- 零数据收集、零网络请求、不申请任何网站主机权限

## 从源码构建
环境要求：[Rust](https://rustup.rs)、`wasm32-unknown-unknown` 编译目标以及 `wasm-bindgen-cli`。

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli   # 版本须与 Cargo.lock 一致
cargo xtask build
```

然后打开 `chrome://extensions`，启用**开发者模式**，点击**加载已解压的扩展程序**，并选择 `dist/` 文件夹。

## 工作原理
`chrome.tabCapture` → Offscreen 文档 → 运行 Rust DSP 的 `AudioWorklet` → 扬声器输出。
技术细节请参见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)。

## 隐私与支持
- **隐私保护：** MonoAud 在本地 100% 离线处理音频，不收集任何数据、不发起任何网络请求 — 详见 [PRIVACY.md](PRIVACY.md)。
- **支持与缺陷反馈：** 欢迎在 [GitHub Issues](https://github.com/fyb-cyb/monoaud/issues) 提交问题或建议。

## 参与贡献
请参阅 [CONTRIBUTING.md](CONTRIBUTING.md) 和 [AGENTS.md](AGENTS.md)。

## 许可证
基于 [MIT 许可证](LICENSE) 开源发布。

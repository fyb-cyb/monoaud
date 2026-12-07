<p align="center">
  <img src="logo.png" alt="MonoAud" width="520" />
</p>

# MonoAud

> वर्तमान Chrome टैब के ऑडियो को **मोनो** में बदलें। Rust में निर्मित और WebAssembly में संकलित। ओपन सोर्स।

[English](README.md) · [简体中文](README.zh-CN.md) · **हिन्दी** · [Español](README.es.md) · [العربية](README.ar.md) · [Français](README.fr.md) · [বাংলা](README.bn.md) · [Português (Brasil)](README.pt-BR.md) · [Русский](README.ru.md) · [Bahasa Indonesia](README.id.md) · [Türkçe](README.tr.md)

**स्थिति:** ✅ मुख्य सुविधाएँ तैयार हैं और `dist/` में पैकेज की गई हैं। Chrome में अनपैक्ड एक्सटेंशन के रूप में लोड करने के लिए तैयार; देखें [docs/TASKS.md](docs/TASKS.md)।

## क्यों?
- एक कान में सुनने की समस्या
- केवल एक ईयरबड का उपयोग करना
- खराब मिक्स किया गया स्टीरियो ऑडियो (जैसे वाद्य यंत्र या आवाज़ का केवल एक तरफ आना)

Windows/macOS में सिस्टम-वाइड मोनो स्विच होता है। MonoAud यह **प्रति टैब** करता है।

## मुख्य विशेषताएँ
- वर्तमान टैब के लिए एक-क्लिक मोनो (एक साथ कई टैब का समर्थन)
- मोड: औसत (Average), समान शक्ति (Equal power), केवल बायाँ (Left only), केवल दायाँ (Right only)
- बैलेंस, वॉल्यूम बूस्ट (200% तक) और सॉफ्ट लिमिटर नियंत्रण
- 5.1 / 7.1 सराउंड डाउनमिक्स (ITU-R BS.775)
- कीबोर्ड शॉर्टकट `Alt+Shift+M`
- RTL समर्थन सहित 11 भाषाओं में लोकलाइज़ेशन (`en`, `zh_CN`, `hi`, `es`, `ar`, `fr`, `bn`, `pt_BR`, `ru`, `id`, `tr`)
- कोई डेटा संग्रह नहीं, कोई नेटवर्क एक्सेस नहीं, कोई होस्ट अनुमति नहीं

## स्रोत से बिल्ड करें
आवश्यकताएँ: [Rust](https://rustup.rs), `wasm32-unknown-unknown` टारगेट और `wasm-bindgen-cli`।

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli   # संस्करण Cargo.lock से मेल खाना चाहिए
cargo xtask build
```

इसके बाद `chrome://extensions` खोलें, **Developer mode** चालू करें, **Load unpacked** पर क्लिक करें और `dist/` फ़ोल्डर चुनें।

## यह कैसे काम करता है
`chrome.tabCapture` → ऑफ़स्क्रीन डॉक्यूमेंट → Rust DSP चलाने वाला `AudioWorklet` → स्पीकर।
विवरण के लिए [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) देखें।

## गोपनीयता और सहायता
- **गोपनीयता:** MonoAud ऑडियो को 100% स्थानीय रूप से प्रोसेस करता है, बिना किसी डेटा संग्रह या नेटवर्क अनुरोध के — देखें [PRIVACY.md](PRIVACY.md)।
- **सहायता और बग रिपोर्ट:** किसी भी समस्या या सुझाव के लिए [GitHub Issues](https://github.com/fyb-cyb/monoaud/issues) पर इश्यू खोलें।

## योगदान
[CONTRIBUTING.md](CONTRIBUTING.md) और [AGENTS.md](AGENTS.md) देखें।

## लाइसेंस
[MIT लाइसेंस](LICENSE) के तहत लाइसेंस प्राप्त।

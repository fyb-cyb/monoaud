<p align="center">
  <img src="logo.png" alt="MonoAud" width="520" />
</p>

# MonoAud

> বর্তমান Chrome ট্যাবের অডিওকে **মনো**তে রূপান্তর করুন। Rust-এ লেখা এবং WebAssembly-তে কম্পাইল করা। ওপেন সোর্স।

[English](README.md) · [简体中文](README.zh-CN.md) · [हिन्दी](README.hi.md) · [Español](README.es.md) · [العربية](README.ar.md) · [Français](README.fr.md) · **বাংলা** · [Português (Brasil)](README.pt-BR.md) · [Русский](README.ru.md) · [Bahasa Indonesia](README.id.md) · [Türkçe](README.tr.md)

**অবস্থা:** ✅ মূল ফিচারগুলো সম্পন্ন এবং `dist/` ফোল্ডারে প্যাকেজ করা হয়েছে। Chrome-এ আনপ্যাকড এক্সটেনশন হিসেবে লোড করার জন্য প্রস্তুত; দেখুন [docs/TASKS.md](docs/TASKS.md)।

## কেন ব্যবহার করবেন?
- এক কানে শ্রবণশক্তি কম থাকা
- কেবল একটি ইয়ারবাড ব্যবহার করা
- ভারসাম্যহীন স্টেরিও মিক্স (যেমন কেবল এক পাশে শোনা যাওয়া বাদ্যযন্ত্র বা কণ্ঠ)

Windows/macOS-এ পুরো সিস্টেমের জন্য মনো সুইচ থাকে। MonoAud এটি **প্রতিটি ট্যাবের জন্য আলাদাভাবে** করে।

## বৈশিষ্ট্যসমূহ
- বর্তমান ট্যাবের জন্য এক ক্লিকে মনো (একসাথে একাধিক ট্যাবে সমর্থিত)
- মোড: গড় (Average), সমান শক্তি (Equal power), শুধু বাম (Left only), শুধু ডান (Right only)
- ব্যালেন্স, ভলিউম বুস্ট (২০০% পর্যন্ত) এবং সফট লিমিটার নিয়ন্ত্রণ
- 5.1 / 7.1 সারাউন্ড ডাউনমিক্স (ITU-R BS.775)
- কীবোর্ড শর্টকাট `Alt+Shift+M`
- RTL সমর্থনসহ ১১টি ভাষায় লোকালাইজেশন (`en`, `zh_CN`, `hi`, `es`, `ar`, `fr`, `bn`, `pt_BR`, `ru`, `id`, `tr`)
- কোনো ডেটা সংগ্রহ নয়, কোনো নেটওয়ার্ক অ্যাক্সেস নয়, কোনো হোস্ট পারমিশন নয়

## সোর্স থেকে বিল্ড করুন
প্রয়োজনীয়তা: [Rust](https://rustup.rs), `wasm32-unknown-unknown` টার্গেট এবং `wasm-bindgen-cli`।

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli   # সংস্করণ Cargo.lock-এর সাথে মিলতে হবে
cargo xtask build
```

এরপর `chrome://extensions` খুলুন, **Developer mode** চালু করুন, **Load unpacked**-এ ক্লিক করুন এবং `dist/` ফোল্ডারটি নির্বাচন করুন।

## কীভাবে কাজ করে
`chrome.tabCapture` → অফস্ক্রিন ডকুমেন্ট → Rust DSP চালানো `AudioWorklet` → স্পিকার।
বিস্তারিত জানতে দেখুন [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)।

## গোপনীয়তা ও সহায়তা
- **গোপনীয়তা:** MonoAud ১০০% স্থানীয়ভাবে অডিও প্রসেস করে, কোনো ডেটা সংগ্রহ বা নেটওয়ার্ক অনুরোধ ছাড়াই — দেখুন [PRIVACY.md](PRIVACY.md)।
- **সহায়তা ও বাগ রিপোর্ট:** [GitHub Issues](https://github.com/fyb-cyb/monoaud/issues)-এ ইস্যু খুলুন।

## অবদান রাখুন
দেখুন [CONTRIBUTING.md](CONTRIBUTING.md) এবং [AGENTS.md](AGENTS.md)।

## লাইসেন্স
[MIT লাইসেন্স](LICENSE)-এর অধীনে লাইসেন্সপ্রাপ্ত।

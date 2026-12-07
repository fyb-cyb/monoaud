<p align="center">
  <img src="logo.png" alt="MonoAud" width="520" />
</p>

<div dir="rtl">

# MonoAud

> حوّل صوت علامة تبويب Chrome الحالية إلى **مونو** (أحادي). مكتوب بلغة Rust ومترجم إلى WebAssembly. مفتوح المصدر.

[English](README.md) · [简体中文](README.zh-CN.md) · [हिन्दी](README.hi.md) · [Español](README.es.md) · **العربية** · [Français](README.fr.md) · [বাংলা](README.bn.md) · [Português (Brasil)](README.pt-BR.md) · [Русский](README.ru.md) · [Bahasa Indonesia](README.id.md) · [Türkçe](README.tr.md)

**الحالة:** ✅ الميزات الأساسية مكتملة ومُحزّمة في مجلد `dist/` وجاهزة للتحميل كإضافة غير مضغوطة في Chrome؛ راجع [docs/TASKS.md](docs/TASKS.md).

## لماذا MonoAud؟
- ضعف السمع في إحدى الأذنين
- الاستماع باستخدام سماعة أذن واحدة
- مقاطع ستيريو سيئة التوزيع (مثل صوت أو آلات في جهة واحدة فقط)

يوفر Windows وmacOS خيار مونو للنظام بأكمله، بينما يتيح MonoAud ذلك **لكل علامة تبويب على حدة**.

## الميزات
- تفعيل المونو بنقرة واحدة لعلامة التبويب الحالية (يدعم عدة تبويبات في وقت واحد)
- الأوضاع: المتوسط (Average)، الطاقة المتساوية (Equal power)، الأيسر فقط، الأيمن فقط
- التحكم في التوازن، ومستوى الصوت (حتى 200%)، والمحدد اللطيف (Soft limiter)
- دمج الصوت المحيطي 5.1 / 7.1 وفق معيار ITU-R BS.775
- اختصار لوحة المفاتيح `Alt+Shift+M`
- واجهة مترجمة إلى 11 لغة مع دعم كامل للاتجاه من اليمين إلى اليسار RTL (`en`, `zh_CN`, `hi`, `es`, `ar`, `fr`, `bn`, `pt_BR`, `ru`, `id`, `tr`)
- بدون جمع بيانات، بدون اتصال بالشبكة، وبدون أذونات للمواقع

## البناء من الكود المصدري
المتطلبات: [Rust](https://rustup.rs)، وهدف `wasm32-unknown-unknown`، وأداة `wasm-bindgen-cli`.

<div dir="ltr">

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli   # يجب أن يطابق الإصدار في Cargo.lock
cargo xtask build
```

</div>

بعد ذلك افتح `chrome://extensions`، وفعّل **وضع مطوّر البرامج (Developer mode)**، واضغط على **تحميل إضافة غير مضغوطة (Load unpacked)** ثم اختر مجلد `dist/`.

## كيف يعمل؟
`chrome.tabCapture` ← مستند offscreen ← وحدة `AudioWorklet` تشغّل معالجة Rust DSP ← السماعات.
التفاصيل في [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## الخصوصية والدعم
- **الخصوصية:** يعالج MonoAud الصوت محليًا بنسبة 100% دون جمع أي بيانات أو إجراء أي طلبات شبكة — راجع [PRIVACY.md](PRIVACY.md).
- **الدعم والإبلاغ عن الأخطاء:** يمكنك فتح تذكرة عبر [GitHub Issues](https://github.com/fyb-cyb/monoaud/issues).

## المساهمة
راجع [CONTRIBUTING.md](CONTRIBUTING.md) و[AGENTS.md](AGENTS.md).

## الترخيص
مرخّص بموجب [رخصة MIT](LICENSE).

</div>

// AudioWorkletProcessor shell around the Rust DSP (crates/mono-worklet).
//
// The worklet scope has no fetch(), so the offscreen document compiles
// pkg/mono_worklet.wasm and passes the WebAssembly.Module in
// processorOptions.module. We instantiate it synchronously here.
//
// Real-time rules: no allocations / no logging inside process().

const MAX_CHANNELS = 8;
const MODE_MAP = {
  average: 0,
  equal_power: 1,
  left_only: 2,
  right_only: 3,
};

class MonoProcessor extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const { module, settings } = options?.processorOptions ?? {};
    this.wasm = null;
    this.frames = 128;
    this.memoryBuffer = null;
    this.views = new Array(MAX_CHANNELS);

    if (module) {
      const instance = new WebAssembly.Instance(module, {});
      this.wasm = instance.exports;
      this.frames = this.wasm.mono_init();
      this.ensureViews();
      if (settings) this.applyParams(settings);
    }

    // Parameter updates from offscreen.rs
    this.port.onmessage = ({ data }) => {
      if (!this.wasm || data?.type !== "params") return;
      this.applyParams(data);
    };
  }

  ensureViews() {
    if (!this.wasm) return;
    const buf = this.wasm.memory.buffer;
    if (this.memoryBuffer === buf) return;
    this.memoryBuffer = buf;
    for (let i = 0; i < MAX_CHANNELS; i++) {
      this.views[i] = new Float32Array(
        buf,
        this.wasm.mono_channel_ptr(i),
        this.frames,
      );
    }
  }

  applyParams(data) {
    if (!this.wasm || !data) return;
    if (data.mode !== undefined) {
      const mode =
        typeof data.mode === "number" ? data.mode : (MODE_MAP[data.mode] ?? 0);
      this.wasm.mono_set_mode(mode);
    }
    if (typeof data.balance === "number") {
      this.wasm.mono_set_balance(data.balance);
    }
    if (typeof data.gain === "number") {
      this.wasm.mono_set_gain(data.gain);
    }
    if (typeof data.soft_clip === "boolean") {
      this.wasm.mono_set_soft_clip(data.soft_clip ? 1 : 0);
    }
  }

  process(inputs, outputs) {
    const input = inputs[0];
    const output = outputs[0];
    if (!output || output.length === 0) return true;
    if (!input || input.length === 0) return true;

    if (!this.wasm) {
      // Fallback: pass-through until wasm is ready.
      for (let c = 0; c < output.length; c++) {
        output[c].set(input[c] ?? input[0]);
      }
      return true;
    }

    this.ensureViews();

    const chCount = Math.min(input.length, MAX_CHANNELS);
    const frames = Math.min(input[0].length, output[0].length, this.frames);
    if (frames === 0) return true;

    for (let c = 0; c < chCount; c++) {
      const src = input[c];
      if (src.length === this.frames) {
        this.views[c].set(src);
      } else {
        this.views[c].set(src.subarray(0, frames));
      }
    }

    this.wasm.mono_process(frames, chCount);

    const mono =
      frames === this.frames
        ? this.views[0]
        : this.views[0].subarray(0, frames);
    for (let c = 0; c < output.length; c++) {
      output[c].set(mono);
    }
    return true;
  }
}

registerProcessor("mono-processor", MonoProcessor);

// AudioWorkletProcessor shell around the Rust DSP (crates/mono-worklet).
//
// The worklet scope has no fetch(), so the offscreen document compiles
// pkg/mono_worklet.wasm and passes the WebAssembly.Module in
// processorOptions.module. We instantiate it synchronously here.
//
// Real-time rules: no allocations / no logging inside process().

class MonoProcessor extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const { module } = options.processorOptions ?? {};
    this.wasm = null;
    this.views = [];

    if (module) {
      const instance = new WebAssembly.Instance(module, {});
      this.wasm = instance.exports;
      this.frames = this.wasm.mono_init();
      // TODO(v0.1): create Float32Array views for each channel once
      //   this.views[i] = new Float32Array(this.wasm.memory.buffer, this.wasm.mono_channel_ptr(i), this.frames)
      //   (recreate views if memory.buffer changes)
    }

    // Parameter updates from offscreen.rs
    this.port.onmessage = ({ data }) => {
      if (!this.wasm || data?.type !== "params") return;
      // TODO(v0.2): mono_set_mode / mono_set_balance / mono_set_gain / mono_set_soft_clip
    };
  }

  process(inputs, outputs) {
    const input = inputs[0];
    const output = outputs[0];
    if (!input || input.length === 0) return true;

    if (!this.wasm) {
      // Fallback: pass-through until wasm is ready.
      for (let c = 0; c < output.length; c++) output[c].set(input[c] ?? input[0]);
      return true;
    }

    // TODO(v0.1):
    //   1. copy input[c] -> this.views[c]
    //   2. this.wasm.mono_process(frames, input.length)
    //   3. copy this.views[0..] -> output[c] (every output channel gets mono)
    for (let c = 0; c < output.length; c++) output[c].set(input[c] ?? input[0]);
    return true;
  }
}

registerProcessor("mono-processor", MonoProcessor);

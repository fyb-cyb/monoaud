// AudioWorkletProcessor shell around the Rust DSP (crates/mono-worklet).
//
// The worklet scope has no fetch(), so the offscreen document compiles
// pkg/mono_worklet.wasm and passes the WebAssembly.Module in
// processorOptions.module. We instantiate it synchronously here.
//
// Real-time rules: no allocations / no logging inside process().

const MAX_CHANNELS = 8;
const METER_INTERVAL_QUANTA = 18;
const MODE_MAP = {
  average: 0,
  equal_power: 1,
  left_only: 2,
  right_only: 3,
};
const ROUTE_MAP = {
  both: 0,
  left_only: 1,
  right_only: 2,
};

class MonoProcessor extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const { module, settings } = options?.processorOptions ?? {};
    this.wasm = null;
    this.frames = 128;
    this.memoryBuffer = null;
    this.views = new Array(MAX_CHANNELS);
    this.meterEnabled = false;
    this.meterQuanta = 0;
    this.stopped = false;
    this.meterMsg = { type: "meter", peak: 0, rms: 0, clipped: false };

    if (module) {
      const instance = new WebAssembly.Instance(module, {});
      this.wasm = instance.exports;
      this.frames = this.wasm.mono_init();
      this.ensureViews();
      if (settings) this.applyParams(settings);
    }

    // Parameter and metering updates from offscreen.rs
    this.port.onmessage = ({ data }) => {
      if (!this.wasm || !data) return;
      if (data.type === "params") {
        this.applyParams(data);
      } else if (data.type === "meter") {
        const enabled = Boolean(data.enabled);
        this.meterEnabled = enabled;
        this.meterQuanta = 0;
        this.wasm.mono_set_metering(enabled ? 1 : 0);
      } else if (data.type === "stop") {
        this.stopped = true;
        this.meterEnabled = false;
      }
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
    if (data.output_route !== undefined) {
      const route =
        typeof data.output_route === "number"
          ? data.output_route
          : (ROUTE_MAP[data.output_route] ?? 0);
      this.wasm.mono_set_output_route(route);
    }
    if (typeof data.phase_invert_right === "boolean") {
      this.wasm.mono_set_phase_invert(data.phase_invert_right ? 1 : 0);
    }
  }

  process(inputs, outputs) {
    if (this.stopped) return false;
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

    const outLeft =
      frames === this.frames
        ? this.views[0]
        : this.views[0].subarray(0, frames);
    const outRight =
      frames === this.frames
        ? this.views[1]
        : this.views[1].subarray(0, frames);

    output[0].set(outLeft);
    if (output.length > 1) {
      output[1].set(outRight);
    }
    for (let c = 2; c < output.length; c++) {
      output[c].set(outLeft);
    }

    if (this.meterEnabled) {
      this.meterQuanta += 1;
      if (this.meterQuanta >= METER_INTERVAL_QUANTA) {
        this.meterQuanta = 0;
        this.meterMsg.peak = this.wasm.mono_meter_peak();
        this.meterMsg.rms = this.wasm.mono_meter_rms();
        this.meterMsg.clipped = this.wasm.mono_meter_clipped() !== 0;
        this.wasm.mono_meter_reset();
        this.port.postMessage(this.meterMsg);
      }
    }

    return true;
  }
}

registerProcessor("mono-processor", MonoProcessor);

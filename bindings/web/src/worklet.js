class XVoiceCaptureProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.buffer = new Float32Array(1280);
    this.fill = 0;
  }

  process(inputs) {
    const channels = inputs[0];
    if (!channels || channels.length === 0) {
      return true;
    }
    const length = channels[0].length;
    for (let i = 0; i < length; i++) {
      let sample = 0;
      for (let c = 0; c < channels.length; c++) {
        sample += channels[c][i];
      }
      this.buffer[this.fill++] = sample / channels.length;
      if (this.fill === this.buffer.length) {
        this.port.postMessage(this.buffer.slice());
        this.fill = 0;
      }
    }
    return true;
  }
}

registerProcessor("xvoice-capture", XVoiceCaptureProcessor);

import { SAMPLE_RATE } from "./constants.js";

export async function createMicCapture(engine, workletUrl) {
  const stream = await navigator.mediaDevices.getUserMedia({
    audio: {
      echoCancellation: true,
      noiseSuppression: true,
      autoGainControl: true,
      channelCount: 1,
    },
  });
  const context = new AudioContext({ sampleRate: SAMPLE_RATE });
  await context.audioWorklet.addModule(workletUrl);
  const source = context.createMediaStreamSource(stream);
  const node = new AudioWorkletNode(context, "xvoice-capture");
  node.port.onmessage = (message) => {
    engine.pushSamples(message.data);
  };
  source.connect(node);
  return {
    context,
    stream,
    async stop() {
      node.port.onmessage = null;
      source.disconnect();
      node.disconnect();
      for (const track of stream.getTracks()) {
        track.stop();
      }
      await context.close();
    },
  };
}

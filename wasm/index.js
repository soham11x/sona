/** Instantiate once, then render scores synchronously to interleaved stereo PCM. */
export async function createSona(bytes) {
  if (bytes === undefined) {
    const url = new URL("./sona.wasm", import.meta.url);
    if (url.protocol === "file:" && typeof process !== "undefined" && process.versions?.node) {
      const { readFile } = await import("node:fs/promises");
      bytes = await readFile(url);
    } else {
      const response = await fetch(url);
      if (!response.ok) throw new Error(`Loading ${url}: ${response.status}`);
      bytes = await response.arrayBuffer();
    }
  }
  const { instance } = await WebAssembly.instantiate(bytes);
  const api = instance.exports;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  function invoke(text, operation) {
    const source = encoder.encode(text);
    const input = api.source_buffer(source.length);
    new Uint8Array(api.memory.buffer, input, source.length).set(source);
    const length = operation();
    return decoder.decode(new Uint8Array(api.memory.buffer, api.info_buffer(), length));
  }
  return {
    request(line) {
      return invoke(line, api.mcp_request);
    },
    render(code) {
      const metrics = JSON.parse(invoke(code, api.evaluate));
      if (!metrics.ok) throw new Error(metrics.error);
      const pcm = new Float32Array(api.memory.buffer, api.audio_buffer(), metrics.frames * 2).slice();
      return { metrics, pcm };
    }
  };
}

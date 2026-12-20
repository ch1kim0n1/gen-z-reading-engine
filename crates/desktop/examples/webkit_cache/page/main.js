// Shows and plays the known files. "blob" is what the app does today: bytes over
// `invoke`, a Blob, an object URL, then <img> (ui/src/Reader.tsx) or Audio
// (ui/src/player.ts). The other ways are there to compare.
const { invoke } = window.__TAURI__.core;
const stage = document.getElementById("stage");
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const say = (text) => {
  document.getElementById("log").textContent += text + "\n";
  return invoke("note", { text });
};

async function picture(url) {
  const img = new Image();
  img.src = url;
  stage.replaceChildren(img);
  await img.decode();
  await wait(1200);
  return `${img.naturalWidth}x${img.naturalHeight}`;
}

const audio = new Audio();
async function sound(url) {
  audio.src = url;
  await audio.play();
  await wait(1500);
  const first = audio.currentTime;
  if (audio.duration > 20) {
    // The learner jumps to a later place and listens on.
    audio.currentTime = audio.duration / 2;
    await wait(1500);
  }
  audio.pause();
  return `${audio.duration.toFixed(1)} s long, played to ${first.toFixed(1)} s, then ${audio.currentTime.toFixed(1)} s`;
}

async function decodedPicture(name) {
  const pixels = new Uint8ClampedArray(await invoke("media_decoded", { name }));
  const side = Math.sqrt(pixels.length / 4);
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = side;
  canvas.getContext("2d").putImageData(new ImageData(pixels, side, side), 0, 0);
  stage.replaceChildren(canvas);
  await wait(1200);
  return `${side}x${side}`;
}

async function decodedSound(name) {
  const samples = new Float32Array(await invoke("media_decoded", { name }));
  const ctx = new AudioContext();
  const buffer = ctx.createBuffer(2, samples.length / 2, 44100);
  for (const c of [0, 1]) {
    const channel = buffer.getChannelData(c);
    for (let i = 0; i < channel.length; i++) channel[i] = samples[i * 2 + c];
  }
  const source = ctx.createBufferSource();
  source.buffer = buffer;
  source.connect(ctx.destination);
  await ctx.resume();
  source.start(0, 30);
  await wait(1500);
  const at = ctx.currentTime;
  await ctx.close();
  return `${buffer.duration.toFixed(1)} s long, played ${at.toFixed(1)} s`;
}

async function show(f, port) {
  if (f.way === "decoded") return f.sound ? decodedSound(f.name) : decodedPicture(f.name);
  let url = { http: `http://127.0.0.1:${port}/${f.name}`, scheme: `sealed://localhost/${f.name}` }[f.way];
  if (f.way === "data") url = `data:${f.mime};base64,${await invoke("media_base64", { name: f.name })}`;
  if (f.way === "blob") {
    const bytes = await invoke("media", { name: f.name });
    url = URL.createObjectURL(new Blob([bytes], f.mime ? { type: f.mime } : {}));
  }
  try {
    return await (f.sound ? sound(url) : picture(url));
  } finally {
    if (f.way === "blob") URL.revokeObjectURL(url);
  }
}

async function run() {
  const { files, port } = await invoke("plan");
  let searched = false;
  for (const f of files) {
    if (f.way === "http" && !searched) {
      // Everything from memory so far, before the cache gets its own two.
      await invoke("look", { after: "all files from memory" });
      searched = true;
    }
    try {
      await say(`shown ${f.name} (${f.way}): ${await show(f, port)}`);
    } catch (e) {
      await say(`FAILED ${f.name} (${f.way}): ${e}`);
    }
  }
  // WebKit writes its cache with a delay.
  await wait(10000);
  await invoke("look", { after: "the control and 10 s" });
  await invoke("finish");
}
run().catch((e) => say(`FAILED: ${e}`).then(() => invoke("finish")));

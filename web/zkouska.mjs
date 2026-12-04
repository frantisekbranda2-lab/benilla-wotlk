// Zkouska klienta v prohlizeci bez okna: pusti Chrome v rezimu headless, otevre stranku,
// zapise vypis konzole a po zadane dobe ulozi snimek obrazovky. Bez zavislosti (Node 22+,
// protokol Chrome DevTools pres vestaveny WebSocket).
//
//   node web/zkouska.mjs --url http://127.0.0.1:8090/ --sekund 40 --snimek out.png --log out.log
//
// Volitelne: --chrome <cesta k chrome.exe>, --profil <slozka profilu>, --sirka 1280 --vyska 800,
// --snimky 10,20,30 (dalsi snimky v techto sekundach, soubory out-10.png, ...),
// --klik x,y@s (klik mysi na souradnice v sekunde s; lze opakovat), --text "abc"@s (psani).
import { spawn } from 'node:child_process';
import { writeFileSync, mkdirSync, appendFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';

const arg = (jmeno, vychozi) => {
  const i = process.argv.indexOf('--' + jmeno);
  return i > 0 ? process.argv[i + 1] : vychozi;
};
const argy = (jmeno) => process.argv.flatMap((a, i) => (a === '--' + jmeno ? [process.argv[i + 1]] : []));

const url = arg('url', 'http://127.0.0.1:8090/');
const sekund = Number(arg('sekund', '30'));
const snimek = arg('snimek', 'zkouska.png');
const log = arg('log', 'zkouska.log');
const sirka = Number(arg('sirka', '1280'));
const vyska = Number(arg('vyska', '800'));
const chrome = arg('chrome', 'C:/Program Files/Google/Chrome/Application/chrome.exe');
const profil = arg('profil', join(tmpdir(), 'hd-web-zkouska-profil'));
const port = Number(arg('port', '9333'));
const dalsi = (arg('snimky', '') || '').split(',').filter(Boolean).map(Number);
const kliky = argy('klik').map((k) => {
  const [xy, s] = k.split('@');
  const [x, y] = xy.split(',').map(Number);
  return { x, y, s: Number(s) };
});
const texty = argy('text').map((t) => {
  const i = t.lastIndexOf('@');
  return { text: t.slice(0, i), s: Number(t.slice(i + 1)) };
});
const klavesy = argy('klavesa').map((t) => {
  const i = t.lastIndexOf('@');
  return { key: t.slice(0, i), s: Number(t.slice(i + 1)) };
});

mkdirSync(profil, { recursive: true });
mkdirSync(dirname(log) || '.', { recursive: true });
writeFileSync(log, '');
const zapis = (radek) => appendFileSync(log, radek + '\n');

const proc = spawn(chrome, [
  '--headless=new',
  `--remote-debugging-port=${port}`,
  `--user-data-dir=${profil}`,
  `--window-size=${sirka},${vyska}`,
  '--enable-unsafe-webgpu',
  '--ignore-gpu-blocklist',
  '--enable-gpu',
  '--no-first-run',
  '--no-default-browser-check',
  '--autoplay-policy=no-user-gesture-required',
  '--disable-background-timer-throttling',
  '--disable-renderer-backgrounding',
  'about:blank',
], { stdio: 'ignore' });

const cekej = (ms) => new Promise((r) => setTimeout(r, ms));
let konec = false;
const ukonci = async (kod) => {
  if (konec) return;
  konec = true;
  try { proc.kill(); } catch {}
  await cekej(300);
  process.exit(kod);
};

async function strankaWs() {
  for (let i = 0; i < 100; i++) {
    try {
      const seznam = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      const str = seznam.find((t) => t.type === 'page');
      if (str) return str.webSocketDebuggerUrl;
    } catch {}
    await cekej(100);
  }
  throw new Error('Chrome nenabehl');
}

const ws = new WebSocket(await strankaWs());
await new Promise((ok, chyba) => { ws.onopen = ok; ws.onerror = chyba; });
let id = 0;
const cekajici = new Map();
const posli = (method, params = {}) => new Promise((ok, chyba) => {
  const moje = ++id;
  cekajici.set(moje, { ok, chyba });
  ws.send(JSON.stringify({ id: moje, method, params }));
});
const zacatek = Date.now();
const cas = () => ((Date.now() - zacatek) / 1000).toFixed(1).padStart(6);
const hodnota = (a) => {
  if (a.value !== undefined) return typeof a.value === 'string' ? a.value : JSON.stringify(a.value);
  return a.description || a.unserializableValue || a.type;
};
const pocty = { dotazu: 0, chyb: 0, bajtu: 0 };
ws.onmessage = (e) => {
  const m = JSON.parse(e.data);
  if (m.id) {
    const c = cekajici.get(m.id);
    cekajici.delete(m.id);
    if (c) (m.error ? c.chyba(new Error(m.error.message)) : c.ok(m.result));
    return;
  }
  const p = m.params;
  if (m.method === 'Runtime.consoleAPICalled') {
    // Bevy pise do konzole s `%c` a styly CSS v dalsich argumentech; do logu jde jen text.
    let casti = p.args.map(hodnota);
    const styly = typeof casti[0] === 'string' ? (casti[0].match(/%c/g) || []).length : 0;
    if (styly > 0) casti = [casti[0].replace(/%c/g, ''), ...casti.slice(1 + styly)];
    zapis(`${cas()} [${p.type}] ${casti.join(' ')}`);
  } else if (m.method === 'Runtime.exceptionThrown') {
    const d = p.exceptionDetails;
    zapis(`${cas()} [VYJIMKA] ${d.text} ${d.exception ? (d.exception.description || '') : ''} (${d.url || ''}:${d.lineNumber})`);
  } else if (m.method === 'Log.entryAdded') {
    zapis(`${cas()} [log:${p.entry.level}] ${p.entry.text} ${p.entry.url || ''}`);
  } else if (m.method === 'Network.loadingFailed') {
    zapis(`${cas()} [sit] selhalo ${p.requestId}: ${p.errorText}`);
  } else if (m.method === 'Network.responseReceived') {
    pocty.dotazu += 1;
    if (p.response.status >= 400) {
      pocty.chyb += 1;
      zapis(`${cas()} [sit] ${p.response.status} ${decodeURIComponent(p.response.url)}`);
    }
  } else if (m.method === 'Network.loadingFinished') {
    pocty.bajtu += p.encodedDataLength || 0;
  } else if (m.method === 'Inspector.targetCrashed') {
    zapis(`${cas()} [PAD] stranka spadla`);
  }
};

await posli('Runtime.enable');
await posli('Log.enable');
await posli('Network.enable');
await posli('Page.enable');
await posli('Emulation.setDeviceMetricsOverride', { width: sirka, height: vyska, deviceScaleFactor: 1, mobile: false });
await posli('Page.navigate', { url });

const uloz = async (soubor) => {
  try {
    const { data } = await posli('Page.captureScreenshot', { format: 'png' });
    writeFileSync(soubor, Buffer.from(data, 'base64'));
    zapis(`${cas()} [zkouska] snimek ${soubor}`);
  } catch (e) {
    zapis(`${cas()} [zkouska] snimek selhal: ${e.message}`);
  }
};

const udalosti = [
  ...dalsi.map((s) => ({ s, f: () => uloz(snimek.replace(/\.png$/i, `-${s}.png`)) })),
  ...kliky.map((k) => ({ s: k.s, f: async () => {
    for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) {
      await posli('Input.dispatchMouseEvent', { type, x: k.x, y: k.y, button: type === 'mouseMoved' ? 'none' : 'left', clickCount: type === 'mouseMoved' ? 0 : 1 });
      await cekej(60);
    }
    zapis(`${cas()} [zkouska] klik ${k.x},${k.y}`);
  } })),
  ...texty.map((t) => ({ s: t.s, f: async () => {
    for (const znak of t.text) {
      await posli('Input.dispatchKeyEvent', { type: 'keyDown', text: znak, key: znak, unmodifiedText: znak });
      await posli('Input.dispatchKeyEvent', { type: 'keyUp', key: znak });
      await cekej(40);
    }
    zapis(`${cas()} [zkouska] text ${t.text.length} znaku`);
  } })),
  ...klavesy.map((k) => ({ s: k.s, f: async () => {
    const kody = { Enter: 13, Tab: 9, Escape: 27, Backspace: 8 };
    const zaklad = { key: k.key, code: k.key, windowsVirtualKeyCode: kody[k.key] || 0, nativeVirtualKeyCode: kody[k.key] || 0 };
    await posli('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...zaklad });
    if (k.key === 'Enter') await posli('Input.dispatchKeyEvent', { type: 'char', text: '\r', ...zaklad });
    await posli('Input.dispatchKeyEvent', { type: 'keyUp', ...zaklad });
    zapis(`${cas()} [zkouska] klavesa ${k.key}`);
  } })),
].sort((a, b) => a.s - b.s);

for (const u of udalosti) {
  const zbyva = u.s * 1000 - (Date.now() - zacatek);
  if (zbyva > 0) await cekej(zbyva);
  await u.f();
}
const zbyva = sekund * 1000 - (Date.now() - zacatek);
if (zbyva > 0) await cekej(zbyva);
try {
  const gpu = await posli('Runtime.evaluate', { expression: `(async () => { if (!navigator.gpu) return 'navigator.gpu chybi'; const a = await navigator.gpu.requestAdapter(); if (!a) return 'zadny adapter'; const i = a.info || {}; return 'adapter: ' + (i.vendor || '?') + ' ' + (i.architecture || '') + ' ' + (i.description || ''); })()`, awaitPromise: true, returnByValue: true });
  zapis(`${cas()} [zkouska] WebGPU ${gpu.result.value}`);
} catch (e) {
  zapis(`${cas()} [zkouska] dotaz na WebGPU selhal: ${e.message}`);
}
await uloz(snimek);
zapis(`${cas()} [zkouska] sit: ${pocty.dotazu} odpovedi, ${pocty.chyb} s chybou, ${(pocty.bajtu / 1048576).toFixed(1)} MB`);
await ukonci(0);

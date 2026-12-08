// Zkouska klienta v prohlizeci bez okna: pusti Chrome v rezimu headless, otevre stranku,
// zapise vypis konzole a po zadane dobe ulozi snimek obrazovky. Bez zavislosti (Node 22+,
// protokol Chrome DevTools pres vlastniho klienta WebSocketu ve web/zkouska_ws.mjs; proc ne
// vestaveny WebSocket Node, je popsane tam).
//
//   node web/zkouska.mjs --url http://127.0.0.1:8090/ --sekund 40 --snimek out.png --log out.log
//
// Volitelne: --chrome <cesta k chrome.exe>, --profil <slozka profilu>, --sirka 1280 --vyska 800,
// --snimky 10,20,30 (dalsi snimky v techto sekundach, soubory out-10.png, ...),
// --velikost 2560x1080@20 (ve 20. sekunde zmeni velikost okna, jako kdyz ho hrac roztahne; lze
// opakovat),
// --klik x,y@s (klik mysi na souradnice v sekunde s; lze opakovat), --text "abc"@s (psani),
// --text-soubor heslo.txt@s (napise prvni radek souboru; heslo tak neni v prikazove radce a do
// logu jde u psani vzdy jen pocet znaku),
// --cekej "text@s" (v sekunde s pocka, az konzole stranky vypise radek s timto textem, treba
// "net: in world as"; kdyz uz ho vypsala, neceka. O dobu cekani posune vsechny dalsi kroky i konec
// zkousky, takze scenar nezavisi na tom, jak dlouho se stranka stahuje. Nejdyl ceka
// --cekej-nejdyl sekund, vychozi 180; casy v prepinacich zustavaji jmenovite),
// --klavesa Enter@s, --js "vyraz@s" (vyhodnoti vyraz JavaScriptu na strance a vysledek zapise do
// logu, napr. --js "JSON.stringify(window.__benilla_audio)@20"), --drz KeyW,2@s (podrzi klavesu
// s kodem KeyW dve sekundy, treba chuze dopredu), --skryj od,do (od sekundy `od` do sekundy `do`
// je v popredi jina zalozka, jako kdyz hrac prepne jinam: prohlizec stranku nekresli a jeji
// casovace zpomali; Chrome se pak pousti bez prepinacu, ktere zpomaleni na pozadi vypinaji),
// --rychlost 20 (zpomali stahovani na 20 Mbit/s, odesilani na ctvrtinu, jako u kamarada pres
// internet; --odezva 30 k tomu prida 30 ms na kazdy dotaz HTTP),
// --cpu 60,80 (od 60. do 80. sekundy zaznamena profil procesoru stranky, ulozi ho vedle logu jako
// .cpuprofile a do logu vypise, ve kterych funkcich klienta cas mizi),
// --fps 60,80 (od 60. do 80. sekundy meri casy mezi snimky stranky a do logu zapise pocet snimku
// za sekundu, median a nejdelsi snimek; lze opakovat, useky se nesmi prekryvat),
// --zaseky 84,244 (od 84. do 244. sekundy hleda zaseky: snimky delsi nez 50 ms, jiny prah jako
// treti cislo, --zaseky 84,244,100. U kazdeho vypise, kdy byl, jak dlouho trval, kolik z toho
// stranka pracovala a ve kterych funkcich klienta; nakonec soucet pres vsechny zaseky. Zasek
// s malou praci znamena, ze stranka cekala na prohlizec, typicky na preklad shaderu. Profil se
// ulozi vedle logu jako .zaseky.cpuprofile. Nejde ve stejnem useku jako --cpu. Snimky stranky
// behem porizovani snimku obrazovky (--snimky) se nepocitaji: foceni samo stranku zdrzi.
// K tomu vzdy vypise pulsekundy: snimky za sekundu po pulsekundach, stejne jako ukazatel v rohu
// stranky, tedy median, nejnizsi hodnotu a propady pod 60 % medianu (jinou hranici ve snimcich
// za sekundu da ctvrte cislo, --zaseky 84,244,50,70), a co hlavni vlakno v propadech delalo
// oproti celemu mereni),
// --pohyb 134,234 (od 134. do 234. sekundy vodi hrdinu jako hrac v boji: beha tam a zpet, na
// koncich se otaci klavesami a pri behu se rozhlizi tazenim mysi, pomalu i prudce. Bezi soubezne
// s ostatnimi kroky; do chatu se v te dobe nepise. Treti cislo je sekunda behu rovne na zacatku,
// --pohyb 134,234,4),
// --prepinac "<prepinac Chrome>" (lze opakovat; treba --prepinac "--host-resolver-rules=MAP
// hd.test 127.0.0.1" pro jmeno, ktere vede na tento pocitac, nebo
// --prepinac "--ignore-certificate-errors-spki-list=<otisk klice>", po kterem Chrome bere vlastni
// certifikat serveru jako duveryhodny).
//
// Do logu jde vzdy i to, jak skoncil kazdy WebSocket stranky (spojeni klienta s prihlasovacim
// a hernim serverem): "zkouska: websocket /ws/8085 zavren: kod 1005, ciste, zavrel ho server".
// Kod 1006 (neciste) znamena spojeni, ktere spadlo po ceste; ciste zavreni bez volani stranky
// znamena, ze ho ukoncil server.
//
// Server pro kamarady (HTTPS s vlastnim certifikatem): Chrome nejdriv ukaze varovani. Potvrdit ho
// jako clovek jde napsanim `thisisunsafe` (--text "thisisunsafe@2"), coz je totez jako tlacitko
// Rozsirena nastaveni a odkaz Pokracovat na web. Prihlaseni: kliknout do pole a psat, nebo --js,
// ktery formular vyplni a odesle.
import { spawn } from 'node:child_process';
import { writeFileSync, mkdirSync, appendFileSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { WebSocketBezKomprese } from './zkouska_ws.mjs';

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
for (const t of argy('text-soubor')) {
  const i = t.lastIndexOf('@');
  // Prvni radek souboru, bez znacky BOM a konce radku. Windows PowerShell zapisuje presmerovany
  // vystup (`>`) v UTF-16.
  const bajty = readFileSync(t.slice(0, i));
  const utf16 = bajty[0] === 0xff && bajty[1] === 0xfe;
  const radek = bajty.toString(utf16 ? 'utf16le' : 'utf8').replace(/^\uFEFF/, '').split(/\r?\n/)[0].trim();
  texty.push({ text: radek, s: Number(t.slice(i + 1)) });
}
const klavesy = argy('klavesa').map((t) => {
  const i = t.lastIndexOf('@');
  return { key: t.slice(0, i), s: Number(t.slice(i + 1)) };
});
const drzeni = argy('drz').map((t) => {
  const i = t.lastIndexOf('@');
  const [code, jakDlouho] = t.slice(0, i).split(',');
  return { code, jakDlouho: Number(jakDlouho || '1'), s: Number(t.slice(i + 1)) };
});
const skryti = argy('skryj').map((t) => {
  const [od, az] = t.split(',').map(Number);
  return { od, az };
});
const velikosti = argy('velikost').map((t) => {
  const [rozmer, s] = t.split('@');
  const [w, h] = rozmer.split('x').map(Number);
  return { w, h, s: Number(s) };
});
const prepinace = argy('prepinac');
const rychlost = Number(arg('rychlost', '0'));
const odezva = Number(arg('odezva', '0'));
const cpu = arg('cpu', '');
const zaseky = arg('zaseky', '');
const pohyby = argy('pohyb').map((t) => {
  const [od, az, rovne] = t.split(',').map(Number);
  return { od, az, rovne: rovne || 0 };
});
// Kroky, ktere bezi soubezne s ostatnimi (--pohyb); zkouska na ne pred koncem pocka.
const soubezne = [];
const mereniSnimku = argy('fps').map((t) => {
  const [od, az] = t.split(',').map(Number);
  return { od, az };
});
// Cekani na radek konzole stranky (--cekej) a o kolik uz se kvuli nim posunuly dalsi kroky.
const cekani = argy('cekej').map((t) => {
  const i = t.lastIndexOf('@');
  return { text: t.slice(0, i), s: Number(t.slice(i + 1)), videno: false, hotovo: null };
});
const cekejNejdyl = Number(arg('cekej-nejdyl', '180'));
let zdrzeni = 0;
const vyrazy = argy('js').map((t) => {
  const i = t.lastIndexOf('@');
  return { vyraz: t.slice(0, i), s: Number(t.slice(i + 1)) };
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
  ...(skryti.length ? [] : ['--disable-background-timer-throttling', '--disable-renderer-backgrounding']),
  ...prepinace,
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

async function strankaCil() {
  for (let i = 0; i < 100; i++) {
    try {
      const seznam = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      const str = seznam.find((t) => t.type === 'page');
      if (str) return str;
    } catch {}
    await cekej(100);
  }
  throw new Error('Chrome nenabehl');
}

const cil = await strankaCil();
const ws = new WebSocketBezKomprese(cil.webSocketDebuggerUrl);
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
// Kdyz se ladici spojeni zavre driv, nez zkouska skonci (spadl Chrome, nekdo ho ukoncil), zadna
// dalsi odpoved ani radek konzole uz neprijde a zkouska by visela do nekonecna. Proto to zapise
// a skonci kodem 1. Hru, ktera v tu chvili bezela, uz neni cim ukoncit: zustane na serveru.
ws.onclose = (e) => {
  if (konec) return;
  zapis(`${cas()} [zkouska] ladici spojeni s Chrome se zavrelo (kod ${e.code}), zkouska konci; pokud bezela hra, zustala na serveru rozehrana`);
  ukonci(1);
};
const hodnota = (a) => {
  if (a.value !== undefined) return typeof a.value === 'string' ? a.value : JSON.stringify(a.value);
  return a.description || a.unserializableValue || a.type;
};
const pocty = { dotazu: 0, chyb: 0, bajtu: 0 };
// Odpovedi podle dotazu, at jde na konci rict, co po siti vazilo nejvic.
const odpovedi = new Map();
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
    const radek = casti.join(' ');
    for (const c of cekani) {
      if (!c.videno && radek.includes(c.text)) {
        c.videno = true;
        if (c.hotovo) c.hotovo();
      }
    }
    zapis(`${cas()} [${p.type}] ${radek}`);
  } else if (m.method === 'Runtime.exceptionThrown') {
    const d = p.exceptionDetails;
    zapis(`${cas()} [VYJIMKA] ${d.text} ${d.exception ? (d.exception.description || '') : ''} (${d.url || ''}:${d.lineNumber})`);
  } else if (m.method === 'Log.entryAdded') {
    zapis(`${cas()} [log:${p.entry.level}] ${p.entry.text} ${p.entry.url || ''}`);
  } else if (m.method === 'Network.loadingFailed') {
    zapis(`${cas()} [sit] selhalo ${p.requestId}: ${p.errorText}`);
  } else if (m.method === 'Network.responseReceived') {
    pocty.dotazu += 1;
    odpovedi.set(p.requestId, { url: p.response.url, stav: p.response.status, zMezipameti: Boolean(p.response.fromDiskCache) });
    if (p.response.status >= 400) {
      pocty.chyb += 1;
      zapis(`${cas()} [sit] ${p.response.status} ${decodeURIComponent(p.response.url)}`);
    }
  } else if (m.method === 'Network.loadingFinished') {
    pocty.bajtu += p.encodedDataLength || 0;
    const o = odpovedi.get(p.requestId);
    if (o) o.bajtu = p.encodedDataLength || 0;
  } else if (m.method === 'Inspector.targetCrashed') {
    zapis(`${cas()} [PAD] stranka spadla`);
  }
};

await posli('Runtime.enable');
await posli('Log.enable');
await posli('Network.enable');
if (rychlost > 0 || odezva > 0) {
  const bajtu = rychlost > 0 ? (rychlost * 1e6) / 8 : -1;
  await posli('Network.emulateNetworkConditions', {
    offline: false,
    latency: odezva,
    downloadThroughput: bajtu,
    uploadThroughput: bajtu > 0 ? bajtu / 4 : -1,
  });
  zapis(`${cas()} [zkouska] sit zpomalena: ${rychlost || 'bez omezeni'} Mbit/s, odezva ${odezva} ms`);
}
await posli('Page.enable');
await posli('Emulation.setDeviceMetricsOverride', { width: sirka, height: vyska, deviceScaleFactor: 1, mobile: false });
// Okno bez obrazovky nema fokus, a klavesy by pak nedosly ke hre, dokud by ho stranka nedostala
// nahodou (klikem nebo snimkem). Takhle se stranka chova jako okno v popredi.
try { await posli('Emulation.setFocusEmulationEnabled', { enabled: true }); } catch {}
// Klient pri ztrate spojeni se serverem napise jen "websocket closed". Stranka proto dostane
// obal kolem WebSocketu, ktery do konzole zapise, jak spojeni skoncilo: kod a kdo ho zavrel.
// Zaviraci ramec od serveru (kod 1005 nebo 1000, ciste) znamena, ze spojeni ukoncil herni server
// nebo server stranky; kod 1006 (neciste), ze spadlo po ceste. Protokol DevTools zaviraci ramce
// nehlasi, proto to meri stranka sama.
await posli('Page.addScriptToEvaluateOnNewDocument', { source: `(() => {
  const Puvodni = window.WebSocket;
  if (!Puvodni) return;
  window.WebSocket = new Proxy(Puvodni, {
    construct(cil, argy) {
      const ws = new cil(...argy);
      const cesta = String(argy[0]).replace(/^wss?:\\/\\/[^/]+/, '').replace(/[?#].*$/, '');
      let stranka = false;
      const zavri = ws.close;
      ws.close = function (...a) { stranka = true; return zavri.apply(ws, a); };
      ws.addEventListener('close', (e) => {
        const kdo = stranka ? 'zavrela ho stranka' : e.wasClean ? 'zavrel ho server' : 'spojeni spadlo';
        console.log('zkouska: websocket ' + cesta + ' zavren: kod ' + e.code + ', ' + (e.wasClean ? 'ciste' : 'neciste') + ', ' + kdo);
      });
      return ws;
    },
  });
})();` });
await posli('Page.navigate', { url });

// Kdy se porizovaly snimky obrazovky, v hodinach stranky (performance.now). Porizeni snimku
// zamestna prohlizec: stranka, ktera v tu chvili synchronne cte soubor ze zasoby, na nej ceka
// stovky milisekund. Mereni zaseku proto snimky stranky v techto chvilich nepocita.
const fotoCasy = [];
const hodinyStranky = async () => {
  try {
    const r = await posli('Runtime.evaluate', { expression: 'performance.now()', returnByValue: true });
    return typeof r.result.value === 'number' ? r.result.value : null;
  } catch {
    return null;
  }
};
const uloz = async (soubor) => {
  const od = await hodinyStranky();
  try {
    const { data } = await posli('Page.captureScreenshot', { format: 'png' });
    writeFileSync(soubor, Buffer.from(data, 'base64'));
    zapis(`${cas()} [zkouska] snimek ${soubor}`);
  } catch (e) {
    zapis(`${cas()} [zkouska] snimek selhal: ${e.message}`);
  }
  const az = await hodinyStranky();
  if (od !== null && az !== null) fotoCasy.push([od, az]);
};

const udalosti = [
  // Cekani jsou v seznamu prvni: pri stejnem case probehnou pred ostatnimi kroky.
  ...cekani.map((c) => ({ s: c.s, f: async () => {
    if (c.videno) {
      zapis(`${cas()} [zkouska] cekani na "${c.text}": uz bylo`);
      return;
    }
    const od = Date.now();
    await Promise.race([new Promise((ok) => { c.hotovo = ok; }), cekej(cekejNejdyl * 1000)]);
    zdrzeni += Date.now() - od;
    zapis(`${cas()} [zkouska] cekani na "${c.text}": ${c.videno ? 'dockal se' : 'NEDOCKAL SE'} po ${((Date.now() - od) / 1000).toFixed(1)} s, `
      + `dalsi kroky jsou posunute o ${(zdrzeni / 1000).toFixed(1)} s`);
  } })),
  ...dalsi.map((s) => ({ s, f: () => uloz(snimek.replace(/\.png$/i, `-${s}.png`)) })),
  ...velikosti.map((v) => ({ s: v.s, f: async () => {
    await posli('Emulation.setDeviceMetricsOverride', { width: v.w, height: v.h, deviceScaleFactor: 1, mobile: false });
    zapis(`${cas()} [zkouska] velikost okna ${v.w}x${v.h}`);
  } })),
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
  ...drzeni.map((d) => ({ s: d.s, f: async () => {
    // `code` je fyzicka klavesa (KeyW, Space, ...); pismeno z ni plyne pro `key` a kod Windows.
    const pismeno = /^Key[A-Z]$/.test(d.code) ? d.code.slice(3).toLowerCase() : d.code;
    const vk = /^Key[A-Z]$/.test(d.code) ? d.code.charCodeAt(3) : ({ Space: 32 }[d.code] || 0);
    const zaklad = { key: pismeno, code: d.code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk };
    await posli('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...zaklad });
    await cekej(d.jakDlouho * 1000);
    await posli('Input.dispatchKeyEvent', { type: 'keyUp', ...zaklad });
    zapis(`${cas()} [zkouska] drzeni ${d.code} ${d.jakDlouho} s`);
  } })),
  ...pohyby.map((p) => ({ s: p.od, f: async () => {
    // Hrdina v boji: beh tam a zpet s otockou na koncich a rozhlizeni mysi. Klavesy se drzi
    // (rawKeyDown bez opakovani), mys se taha s tlacitkem: levym se toci jen pohled, pravym
    // i hrdina. Jeden okruh trva 12 s:
    //   0-3 s   beh rovne, pohled se pomalu houpe (leve tlacitko)
    //   3-4 s   otocka klavesou A za behu
    //   4-7 s   beh zpet, v 5. s prudke ohlednuti a zpet (leve tlacitko, 0,25 s tam, 0,25 s zpet)
    //   7-8 s   otocka klavesou D za behu
    //   8-12 s  beh rizeny mysi (prave tlacitko): oblouk vlevo a vpravo, na konci prudke otoceni
    const klavesa = (code) => {
      const vk = code.charCodeAt(3);
      return { key: code.slice(3).toLowerCase(), code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk };
    };
    const drzene = new Set();
    const stiskni = async (code) => { if (!drzene.has(code)) { drzene.add(code); await posli('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...klavesa(code) }); } };
    const pust = async (code) => { if (drzene.delete(code)) await posli('Input.dispatchKeyEvent', { type: 'keyUp', ...klavesa(code) }); };
    // Mys: stred okna, tah se pocita od nej. `tlacitko` je 'left', 'right' nebo null (pustene).
    const stred = { x: Math.round(sirka / 2), y: Math.round(vyska * 0.4) };
    let tlacitko = null;
    let mys = { ...stred };
    const maska = (t) => (t === 'left' ? 1 : t === 'right' ? 2 : 0);
    const mysDo = async (chci, x, y) => {
      if (chci !== tlacitko) {
        if (tlacitko) await posli('Input.dispatchMouseEvent', { type: 'mouseReleased', x: mys.x, y: mys.y, button: tlacitko, buttons: 0, clickCount: 1 });
        mys = { ...stred };
        if (chci) {
          await posli('Input.dispatchMouseEvent', { type: 'mouseMoved', x: mys.x, y: mys.y, button: 'none', buttons: 0 });
          await posli('Input.dispatchMouseEvent', { type: 'mousePressed', x: mys.x, y: mys.y, button: chci, buttons: maska(chci), clickCount: 1 });
        }
        tlacitko = chci;
      }
      if (chci && (x !== mys.x || y !== mys.y)) {
        mys = { x, y };
        await posli('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, button: chci, buttons: maska(chci) });
      }
    };
    // Vychyleni mysi od stredu v bodech v case `t` okruhu a ktere tlacitko se drzi.
    const okruh = (t) => {
      if (t < 3) return { klavesy: ['KeyW'], mys: 'left', dx: 160 * Math.sin((t / 3) * 2 * Math.PI) };
      if (t < 4) return { klavesy: ['KeyW', 'KeyA'], mys: null, dx: 0 };
      if (t < 7) {
        // Prudke ohlednuti: 500 bodu za ctvrt sekundy a zpet.
        const u = t - 5;
        const dx = u < 0 || u > 0.5 ? 0 : 500 * (u < 0.25 ? u / 0.25 : (0.5 - u) / 0.25);
        return { klavesy: ['KeyW'], mys: 'left', dx };
      }
      if (t < 8) return { klavesy: ['KeyW', 'KeyD'], mys: null, dx: 0 };
      // Rizeni mysi: oblouk vlevo, vpravo a v 11. sekunde prudke otoceni o 600 bodu.
      const u = t - 8;
      const dx = u < 3 ? 220 * Math.sin((u / 3) * 2 * Math.PI) : 600 * Math.min(1, (u - 3) / 0.3);
      return { klavesy: ['KeyW'], mys: 'right', dx };
    };
    const beh = (async () => {
      const zacal = Date.now();
      const trva = (p.az - p.od) * 1000;
      zapis(`${cas()} [zkouska] pohyb: hrdina beha a rozhlizi se ${p.az - p.od} s`);
      try {
        if (p.rovne > 0) {
          await stiskni('KeyW');
          await cekej(p.rovne * 1000);
        }
        const odOkruhu = Date.now();
        while (Date.now() - zacal < trva) {
          const k = okruh(((Date.now() - odOkruhu) / 1000) % 12);
          for (const code of ['KeyW', 'KeyA', 'KeyD']) await (k.klavesy.includes(code) ? stiskni(code) : pust(code));
          await mysDo(k.mys, Math.round(stred.x + k.dx), stred.y);
          await cekej(16);
        }
      } catch (e) {
        zapis(`${cas()} [zkouska] pohyb selhal: ${e.message}`);
      }
      try {
        await mysDo(null, stred.x, stred.y);
        for (const code of [...drzene]) await pust(code);
      } catch {}
      zapis(`${cas()} [zkouska] pohyb: konec`);
    })();
    soubezne.push(beh);
  } })),
  ...skryti.flatMap((k) => {
    // Nova zalozka jde do popredi a nase stranka je skryta; `activate` ji vrati.
    let jina = null;
    const viditelnost = async () => {
      const r = await posli('Runtime.evaluate', { expression: 'document.visibilityState', returnByValue: true });
      return hodnota(r.result);
    };
    return [
      { s: k.od, f: async () => {
        jina = (await (await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: 'PUT' })).json()).id;
        await cekej(300);
        zapis(`${cas()} [zkouska] stranka skryta (${await viditelnost()})`);
      } },
      { s: k.az, f: async () => {
        await fetch(`http://127.0.0.1:${port}/json/activate/${cil.id}`);
        if (jina) await fetch(`http://127.0.0.1:${port}/json/close/${jina}`);
        await cekej(300);
        zapis(`${cas()} [zkouska] stranka zpet (${await viditelnost()})`);
      } },
    ];
  }),
  ...mereniSnimku.flatMap((m) => {
    // Casy mezi snimky stranky (requestAnimationFrame) mezi dvema casy. Sber bezi na strance
    // porad, usek si na zacatku jen vyprazdni zasobnik a na konci ho precte.
    const start = `(() => {
      if (!window.__zkouska_snimky) {
        const d = window.__zkouska_snimky = [];
        let posledni = performance.now();
        const f = (t) => { d.push(t - posledni); posledni = t; requestAnimationFrame(f); };
        requestAnimationFrame(f);
      }
      window.__zkouska_snimky.length = 0;
      return 'ok';
    })()`;
    const cti = `(() => {
      const d = (window.__zkouska_snimky || []).splice(0);
      if (!d.length) return '';
      const ms = d.reduce((a, b) => a + b, 0);
      d.sort((a, b) => a - b);
      const q = (p) => d[Math.floor(p * (d.length - 1))];
      return JSON.stringify({ snimku: d.length, ms, p50: q(0.5), p95: q(0.95), p99: q(0.99), max: d[d.length - 1] });
    })()`;
    return [
      { s: m.od, f: async () => {
        await posli('Runtime.evaluate', { expression: start, returnByValue: true });
      } },
      { s: m.az, f: async () => {
        const r = await posli('Runtime.evaluate', { expression: cti, returnByValue: true });
        const v = r.exceptionDetails ? '' : hodnota(r.result);
        if (!v || v[0] !== '{') {
          zapis(`${cas()} [zkouska] snimky ${m.od}-${m.az} s: zadne (stranka nekreslila)`);
          return;
        }
        const s = JSON.parse(v);
        zapis(`${cas()} [zkouska] snimky ${m.od}-${m.az} s: ${(1000 * s.snimku / s.ms).toFixed(1)} za sekundu, `
          + `median ${s.p50.toFixed(1)} ms, 95 % do ${s.p95.toFixed(1)} ms, 99 % do ${s.p99.toFixed(1)} ms, `
          + `nejdelsi ${s.max.toFixed(0)} ms (${s.snimku} snimku)`);
      } },
    ];
  }),
  ...(cpu ? (() => {
    // Profil procesoru stranky mezi dvema casy: kam jde cas hlavniho vlakna (wasm i JavaScript).
    const [od, az] = cpu.split(',').map(Number);
    return [
      { s: od, f: async () => {
        await posli('Profiler.enable');
        await posli('Profiler.setSamplingInterval', { interval: 500 });
        await posli('Profiler.start');
        zapis(`${cas()} [zkouska] profil procesoru bezi`);
      } },
      { s: az, f: async () => {
        const { profile } = await posli('Profiler.stop');
        const soubor = log.replace(/\.log$/i, '') + '.cpuprofile';
        writeFileSync(soubor, JSON.stringify(profile));
        zapis(`${cas()} [zkouska] profil procesoru ulozen: ${soubor} (otevre ho zalozka Performance v nastrojich Chrome)`);
        // Souhrn: cas primo ve funkci (vlastni) a cas ve funkci i v tom, co vola (celkem).
        const uzly = new Map(profile.nodes.map((n) => [n.id, n]));
        const rodic = new Map();
        for (const n of profile.nodes) for (const d of n.children || []) rodic.set(d, n.id);
        const vlastniUzlu = new Map();
        profile.samples.forEach((id, i) => vlastniUzlu.set(id, (vlastniUzlu.get(id) || 0) + (profile.timeDeltas[i] || 0)));
        const jmeno = (n) => n.callFrame.functionName || '(bez jmena)';
        const vlastni = new Map();
        const celkem = new Map();
        let vse = 0;
        for (const [id, us] of vlastniUzlu) {
          vse += us;
          const n = uzly.get(id);
          vlastni.set(jmeno(n), (vlastni.get(jmeno(n)) || 0) + us);
          const videne = new Set();
          for (let k = id; k !== undefined; k = rodic.get(k)) videne.add(jmeno(uzly.get(k)));
          for (const j of videne) celkem.set(j, (celkem.get(j) || 0) + us);
        }
        const radky = (mapa, kolik) => [...mapa.entries()].sort((a, b) => b[1] - a[1]).slice(0, kolik)
          .map(([j, us]) => `${(100 * us / vse).toFixed(1).padStart(5)} % ${j.slice(0, 150)}`);
        zapis(`${cas()} [zkouska] profil: ${(vse / 1e6).toFixed(1)} s, vlastni cas:\n${radky(vlastni, 45).join('\n')}`);
        zapis(`${cas()} [zkouska] profil: cas celkem (funkce i to, co vola):\n${radky(celkem, 70).join('\n')}`);
      } },
    ];
  })() : []),
  ...(zaseky ? (() => {
    // Zaseky: snimky delsi nez prah a co v nich hlavni vlakno delalo. Stranka si zapisuje casy
    // snimku, Chrome k tomu profil procesoru; obe casove osy spoji znacka (funkce `__hd_znacka`,
    // ktera par milisekund pocita a vrati svuj cas na strance, v profilu je videt podle jmena).
    const [od, az, prahArg, propadArg] = zaseky.split(',').map(Number);
    const prah = prahArg || 50;
    const znacka = `(function __hd_znacka() { const a = performance.now(); let x = 0; while (performance.now() - a < 6) x += 1; return JSON.stringify([a, performance.now(), performance.timeOrigin]); })()`;
    const vyhodnot = async (vyraz) => JSON.parse(hodnota((await posli('Runtime.evaluate', { expression: vyraz, returnByValue: true })).result));
    const sber = `(() => { const d = window.__zkouska_casy = []; const f = (t) => { if (window.__zkouska_casy !== d) return; d.push(t); requestAnimationFrame(f); }; requestAnimationFrame(f); return '[]'; })()`;
    const cti = `(() => { const d = window.__zkouska_casy || []; window.__zkouska_casy = null; return JSON.stringify(d); })()`;
    let z1 = null;
    return [
      { s: od, f: async () => {
        await posli('Profiler.enable');
        await posli('Profiler.setSamplingInterval', { interval: 500 });
        await posli('Profiler.start');
        await vyhodnot(sber);
        z1 = await vyhodnot(znacka);
        zapis(`${cas()} [zkouska] zaseky: mereni bezi (snimky nad ${prah} ms)`);
      } },
      { s: az, f: async () => {
        const z2 = await vyhodnot(znacka);
        const casy = await vyhodnot(cti);
        const { profile } = await posli('Profiler.stop');
        const soubor = log.replace(/\.log$/i, '') + '.zaseky.cpuprofile';
        writeFileSync(soubor, JSON.stringify(profile));
        const uzly = new Map(profile.nodes.map((n) => [n.id, n]));
        const rodic = new Map();
        for (const n of profile.nodes) for (const d of n.children || []) rodic.set(d, n.id);
        const jmenoUzlu = (k) => uzly.get(k).callFrame.functionName || '(bez jmena)';
        const zasobniky = new Map();
        const zasobnik = (uzel) => {
          let z = zasobniky.get(uzel);
          if (!z) {
            z = [];
            for (let k = uzel; k !== undefined; k = rodic.get(k)) z.push(jmenoUzlu(k));
            z = [...new Set(z)];
            zasobniky.set(uzel, z);
          }
          return z;
        };
        const n = profile.samples.length;
        const ts = new Float64Array(n + 1);
        let t = profile.startTime;
        for (let i = 0; i < n; i++) { t += profile.timeDeltas[i] || 0; ts[i] = t; }
        ts[n] = profile.endTime || t;
        // Posun mezi casem profilu (mikrosekundy) a casem stranky (milisekundy) z obou znacek.
        // Vzorky znacky tvori dva shluky: prvni na zacatku mereni, druhy na konci.
        const seZnackou = [];
        for (let i = 0; i < n; i++) if (zasobnik(profile.samples[i]).includes('__hd_znacka')) seZnackou.push(i);
        const posuny = [];
        if (seZnackou.length && z1) {
          posuny.push(ts[seZnackou[0]] - z1[0] * 1000);
          const druhy = seZnackou.find((i) => ts[i] > ts[seZnackou[0]] + 1e6);
          if (druhy !== undefined) posuny.push(ts[druhy] - z2[0] * 1000);
        }
        if (!posuny.length) {
          zapis(`${cas()} [zkouska] zaseky: znacka v profilu neni, casy nejdou spojit`);
          return;
        }
        const posun = posuny[0];
        const pocatek = z1[2];
        const sekunda = (ms) => ((pocatek + ms - zacatek) / 1000).toFixed(1).padStart(6);
        const zkrat = (j) => {
          let s = j.replace(/\[[0-9a-f]{16}\]/g, '');
          const i = s.indexOf('benilla_');
          if (i > 12) s = '…' + s.slice(i);
          return s.slice(0, 130);
        };
        const obal = /^(\(root\)|\(program\)|real$|js-to-wasm|wasm-to-js|<?winit|<?bevy_winit|<?bevy_app|<?wasm_bindgen|<?futures_lite|<?async_executor|<?async_task|<?core::|<?alloc::|<?std::|<?bevy_ecs|<?bevy_tasks)/;
        const zajimave = (j) => j.includes('benilla_') || !obal.test(j.replace(/\[[0-9a-f]{16}\]/g, ''));
        const hledej = (us) => {
          let a = 0;
          let b = n;
          while (a < b) { const m = (a + b) >> 1; if (ts[m] < us) a = m + 1; else b = m; }
          return a;
        };
        // Co hlavni vlakno delalo mezi dvema casy stranky (ms): pricte cas funkci do `celkem`
        // (funkce i to, co vola) a `vlastni` (jen funkce sama) a vrati praci v mikrosekundach.
        const secti = (odMs, doMs, celkem, vlastni) => {
          const zac = odMs * 1000 + posun;
          const kon = doMs * 1000 + posun;
          let zabrano = 0;
          for (let k = Math.max(0, hledej(zac) - 1); k < n && ts[k] < kon; k++) {
            const us = Math.min(ts[k + 1], kon) - Math.max(ts[k], zac);
            if (us <= 0) continue;
            const z = zasobnik(profile.samples[k]);
            if (z[0] === '(idle)') continue;
            zabrano += us;
            vlastni.set(z[0], (vlastni.get(z[0]) || 0) + us);
            for (const j of z) celkem.set(j, (celkem.get(j) || 0) + us);
          }
          return zabrano;
        };
        const pulsekundy = () => {
          // Snimky za sekundu po pulsekundach, jako ukazatel v rohu stranky (`ukazatelSnimku`
          // ve web/index.html): okno se zavre prvnim snimkem po 500 ms.
          const okna = [];
          let zacOkna = casy[0];
          let snimku = 0;
          let nejdelsi = 0;
          for (let i = 1; i < casy.length; i++) {
            snimku += 1;
            nejdelsi = Math.max(nejdelsi, casy[i] - casy[i - 1]);
            if (casy[i] - zacOkna >= 500) {
              const foto = fotoCasy.some(([a, b]) => zacOkna <= b + 30 && casy[i] >= a - 30);
              if (!foto) okna.push({ od: zacOkna, az: casy[i], fps: (snimku * 1000) / (casy[i] - zacOkna), snimku, nejdelsi });
              zacOkna = casy[i];
              snimku = 0;
              nejdelsi = 0;
            }
          }
          if (okna.length < 4) return;
          const serazene = okna.map((o) => o.fps).sort((a, b) => a - b);
          const median = serazene[Math.floor(serazene.length / 2)];
          const hranice = propadArg || 0.6 * median;
          const propady = okna.filter((o) => o.fps < hranice).sort((a, b) => a.fps - b.fps);
          const nejnizsi = okna.reduce((a, b) => (b.fps < a.fps ? b : a));
          zapis(`${cas()} [zkouska] pulsekundy ${od}-${az} s: median ${median.toFixed(0)} snimku za sekundu, nejnizsi ${nejnizsi.fps.toFixed(0)} v ${sekunda(nejnizsi.od).trim()} s, `
            + `pod ${hranice.toFixed(0)} (${propadArg ? 'zadana hranice' : '60 % medianu'}) ${propady.length} z ${okna.length} pulsekund`);
          const celkemVse = new Map();
          const vlastniVse = new Map();
          const praceVse = secti(casy[0], casy[casy.length - 1], celkemVse, vlastniVse);
          const dobaVse = (casy[casy.length - 1] - casy[0]) * 1000;
          const snimkuVse = casy.length - 1;
          if (!propady.length) {
            zapis(`${cas()} [zkouska] pulsekundy: hlavni vlakno pracovalo ${(100 * praceVse / dobaVse).toFixed(0)} % casu mereni, ${(praceVse / 1000 / snimkuVse).toFixed(1)} ms na snimek`);
            return;
          }
          const celkemP = new Map();
          const vlastniP = new Map();
          let praceP = 0;
          let dobaP = 0;
          const radkyP = [];
          for (const o of propady) {
            const c = new Map();
            const prace = secti(o.od, o.az, c, vlastniP);
            for (const [j, us] of c) celkemP.set(j, (celkemP.get(j) || 0) + us);
            praceP += prace;
            dobaP += (o.az - o.od) * 1000;
            if (radkyP.length < 12) {
              radkyP.push(`  v ${sekunda(o.od)} s: ${o.fps.toFixed(0).padStart(3)} snimku za sekundu (${o.snimku} snimku, nejdelsi ${o.nejdelsi.toFixed(0)} ms, prace ${(100 * prace / ((o.az - o.od) * 1000)).toFixed(0)} %)`);
            }
          }
          zapis(radkyP.join('\n') + (propady.length > radkyP.length ? `\n  a dalsich ${propady.length - radkyP.length}` : ''));
          // Prace funkce na jeden snimek: v propadech a za cele mereni. Podil na case nic
          // nerekne, klient bez omezeni snimku pracuje porad; co snimek prodlouzilo, je videt
          // az v milisekundach na snimek. Co v propadech narostlo nejvic, to je brzdi; kdyz je
          // prace v propadech malo, ceka stranka na prohlizec nebo grafickou kartu.
          const snimkuP = propady.reduce((a, o) => a + o.snimku, 0);
          const tabulka = (mapaP, mapaVse, kolik, filtr) => [...mapaP.entries()].filter(([j]) => filtr(j))
            .map(([j, us]) => ({ j, p: us / 1000 / snimkuP, v: (mapaVse.get(j) || 0) / 1000 / snimkuVse }))
            .sort((a, b) => (b.p - b.v) - (a.p - a.v)).slice(0, kolik)
            .map((r) => `${r.p.toFixed(2).padStart(7)} ${r.v.toFixed(2).padStart(7)} ${(r.p - r.v).toFixed(2).padStart(7)}  ${zkrat(r.j)}`).join('\n');
          zapis(`${cas()} [zkouska] propady: hlavni vlakno pracovalo ${(100 * praceP / dobaP).toFixed(0)} % casu propadu (za cele mereni ${(100 * praceVse / dobaVse).toFixed(0)} %), `
            + `na snimek ${(praceP / 1000 / snimkuP).toFixed(1)} ms v propadech a ${(praceVse / 1000 / snimkuVse).toFixed(1)} ms celkove. `
            + `Milisekundy na snimek v propadech, celkove a rozdil, razeno podle rozdilu (funkce i to, co volaji):\n${tabulka(celkemP, celkemVse, 45, zajimave)}`);
          zapis(`${cas()} [zkouska] propady: vlastni cas funkci, ms na snimek v propadech, celkove a rozdil:\n${tabulka(vlastniP, vlastniVse, 30, () => true)}`);
        };
        const vsechny = new Map();
        const vsechnyVlastni = new Map();
        let pocet = 0;
        let soucet = 0;
        let prace = 0;
        const radky = [];
        const priFoceni = [];
        for (let i = 0; i + 1 < casy.length; i++) {
          const d = casy[i + 1] - casy[i];
          if (d < prah) continue;
          if (fotoCasy.some(([a, b]) => casy[i] <= b + 30 && casy[i + 1] >= a - 30)) {
            priFoceni.push(`  pri snimku obrazovky v ${sekunda(casy[i])} s: ${d.toFixed(0)} ms (nepocita se)`);
            continue;
          }
          pocet += 1;
          soucet += d;
          const zac = casy[i] * 1000 + posun;
          const kon = casy[i + 1] * 1000 + posun;
          const celkem = new Map();
          const vlastni = new Map();
          let zabrano = 0;
          for (let k = Math.max(0, hledej(zac) - 1); k < n && ts[k] < kon; k++) {
            const us = Math.min(ts[k + 1], kon) - Math.max(ts[k], zac);
            if (us <= 0) continue;
            const z = zasobnik(profile.samples[k]);
            if (z[0] === '(idle)') continue;
            zabrano += us;
            vlastni.set(z[0], (vlastni.get(z[0]) || 0) + us);
            for (const j of z) celkem.set(j, (celkem.get(j) || 0) + us);
          }
          prace += zabrano;
          for (const [j, us] of celkem) vsechny.set(j, (vsechny.get(j) || 0) + us);
          for (const [j, us] of vlastni) vsechnyVlastni.set(j, (vsechnyVlastni.get(j) || 0) + us);
          const nej = [...celkem.entries()].filter(([j]) => zajimave(j)).sort((a, b) => b[1] - a[1]).slice(0, 12)
            .map(([j, us]) => `        ${(us / 1000).toFixed(0).padStart(5)} ms  ${zkrat(j)}`);
          radky.push(`  v ${sekunda(casy[i])} s: ${d.toFixed(0)} ms (prace ${(zabrano / 1000).toFixed(0)} ms)\n${nej.join('\n')}`);
        }
        const doba = casy.length > 1 ? casy[casy.length - 1] - casy[0] : 0;
        zapis(`${cas()} [zkouska] zaseky ${od}-${az} s: ${pocet} snimku nad ${prah} ms, dohromady ${(soucet / 1000).toFixed(1)} s z ${(doba / 1000).toFixed(1)} s `
          + `(${casy.length} snimku, rozdil znacek ${posuny.length > 1 ? ((posuny[1] - posuny[0]) / 1000).toFixed(1) : '?'} ms)`
          + `${priFoceni.length ? `; dalsich ${priFoceni.length} pri snimku obrazovky zkousky se nepocita` : ''}; profil ${soubor}`);
        if (priFoceni.length) zapis(priFoceni.join('\n'));
        if (!pocet) {
          pulsekundy();
          return;
        }
        zapis(radky.join('\n'));
        const prehled = (mapa, kolik, filtr) => [...mapa.entries()].filter(([j]) => filtr(j)).sort((a, b) => b[1] - a[1]).slice(0, kolik)
          .map(([j, us]) => `${(us / 1000).toFixed(0).padStart(7)} ms ${(100 * us / prace).toFixed(1).padStart(5)} %  ${zkrat(j)}`).join('\n');
        zapis(`${cas()} [zkouska] zaseky: prace ve vsech zasecich ${(prace / 1000).toFixed(0)} ms, funkce i to, co volaji:\n${prehled(vsechny, 40, zajimave)}`);
        zapis(`${cas()} [zkouska] zaseky: vlastni cas funkci:\n${prehled(vsechnyVlastni, 25, () => true)}`);
        pulsekundy();
      } },
    ];
  })() : []),
  ...vyrazy.map((v) => ({ s: v.s, f: async () => {
    try {
      const r = await posli('Runtime.evaluate', { expression: v.vyraz, awaitPromise: true, returnByValue: true });
      const hodn = r.exceptionDetails ? 'VYJIMKA ' + (r.exceptionDetails.text || '') : hodnota(r.result);
      zapis(`${cas()} [zkouska] js ${v.vyraz} => ${hodn}`);
    } catch (e) {
      zapis(`${cas()} [zkouska] js ${v.vyraz} selhal: ${e.message}`);
    }
  } })),
].sort((a, b) => a.s - b.s);

for (const u of udalosti) {
  const zbyva = u.s * 1000 + zdrzeni - (Date.now() - zacatek);
  if (zbyva > 0) await cekej(zbyva);
  await u.f();
}
const zbyva = sekund * 1000 + zdrzeni - (Date.now() - zacatek);
if (zbyva > 0) await cekej(zbyva);
await Promise.all(soubezne);
try {
  const gpu = await posli('Runtime.evaluate', { expression: `(async () => { if (!navigator.gpu) return 'navigator.gpu chybi'; const a = await navigator.gpu.requestAdapter(); if (!a) return 'zadny adapter'; const i = a.info || {}; return 'adapter: ' + (i.vendor || '?') + ' ' + (i.architecture || '') + ' ' + (i.description || ''); })()`, awaitPromise: true, returnByValue: true });
  zapis(`${cas()} [zkouska] WebGPU ${gpu.result.value}`);
} catch (e) {
  zapis(`${cas()} [zkouska] dotaz na WebGPU selhal: ${e.message}`);
}
await uloz(snimek);
zapis(`${cas()} [zkouska] sit: ${pocty.dotazu} odpovedi, ${pocty.chyb} s chybou, ${(pocty.bajtu / 1048576).toFixed(1)} MB`);
const nejvetsi = [...odpovedi.values()].filter((o) => o.bajtu > 0).sort((a, b) => b.bajtu - a.bajtu).slice(0, 5);
for (const o of nejvetsi) {
  zapis(`${cas()} [zkouska] sit nejvic: ${(o.bajtu / 1048576).toFixed(1)} MB ${o.stav}${o.zMezipameti ? ' z mezipameti' : ''} ${decodeURIComponent(o.url)}`);
}
const zMezipameti = [...odpovedi.values()].filter((o) => o.zMezipameti).length;
zapis(`${cas()} [zkouska] sit: ${zMezipameti} odpovedi z mezipameti prohlizece`);
await ukonci(0);

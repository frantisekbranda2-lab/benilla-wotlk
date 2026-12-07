// Zasoba: soubory hry ulozene v prohlizeci.
//
// Klient cte kazdy soubor zvlast a pres internet stoji kazdy dotaz cestu tam a zpet. Zasoba si
// proto soubory, o kterych server vi, ze je klient potrebuje, stahne jednim proudem
// (`/data/__zasoba`, crates/benilla-web-host/src/zasoba.rs), ulozi je do IndexedDB a klientovi je
// pak vydava sama:
//
// - `window.__benilla_zasoba(adresa)`: adresa blobu se souborem, `''` pro prazdny soubor, `null`,
//   kdyz soubor neni, `undefined`, kdyz o nem zasoba nevi (klient se pak zepta serveru). Klient
//   cte synchronne (`XMLHttpRequest`), a adresa blobu je jedina cesta, kterou to jde z disku.
// - `window.__benilla_zasoba_ma(adresa)`: `true`, `false`, nebo `undefined`.
// - `window.__benilla_zasoba_cti(adresa)`: slib s bajty souboru pro cteni, ktere umi cekat.
// - `window.fetch` pro dotazy, ktere klient posila sam (modely Hero Defense pres ctecku bevy).
//
// IndexedDB je tu misto mezipameti prohlizece: ta u stranky otevrene pres varovani o certifikatu
// neuklada nic, IndexedDB ano. Kdyz neni ani ta, zustanou soubory do zavreni stranky v pameti.
//
// Vedle souboru hry drzi i samotneho klienta (`klient` dole, Cache Storage).
//
// Ulozeno je to po kusech: jeden zaznam je `Blob` s nekolika megabajty souboru za sebou a seznam
// `[klic, znacka, poloha, delka]`. Soubor se nikdy neprepisuje; kdyz se zmeni (jina znacka v
// seznamu serveru), stahne se do noveho kusu a kus, ze ktereho plati mene nez polovina, se smaze.

const DB = 'hd-zasoba';
const SKLAD = 'kusy';
const KUS = 8 << 20;
const NENI = 0xffffffff;
const POKUSU = 3;

// klic -> { blob, off, size, kus }
const mapa = new Map();
// klice, o kterych vime, ze na serveru nejsou
const chybi = new Set();
let db = null;
let posledni = null;
let nacisto = [];
const sitovyFetch = window.fetch.bind(window);

// Pro zkousky a hledani chyb: `window.__benilla_zasoba_stav`.
const stav = {
  rezim: 'zadna',
  polozek: 0,
  mel: 0,
  stazeno: 0,
  stazeno_bajtu: 0,
  kusu: 0,
  smazano_kusu: 0,
  zasahu: 0,
  zasahu_chybi: 0,
  mimo: 0,
  mimo_klice: [],
  pozadi: 'neni',
  klient: 'neni',
  chyba: null,
};
window.__benilla_zasoba_stav = stav;

// Klic souboru z adresy, stejny, jaky pocita server: cesta, dekodovana, s `/`, malymi pismeny.
function klic(adresa) {
  let cesta = String(adresa);
  if (cesta.startsWith(location.origin)) cesta = cesta.slice(location.origin.length);
  if (!cesta.startsWith('/data/') && !cesta.startsWith('/hd/')) return null;
  const otaznik = cesta.indexOf('?');
  if (otaznik >= 0) cesta = cesta.slice(0, otaznik);
  try {
    cesta = decodeURIComponent(cesta);
  } catch {
    return null;
  }
  return cesta.replaceAll('\\', '/').toLowerCase();
}

function mimo(k) {
  stav.mimo += 1;
  if (stav.mimo_klice.length < 500) stav.mimo_klice.push(k);
}

function hacky() {
  window.__benilla_zasoba = (adresa) => {
    const k = klic(adresa);
    if (k === null) return undefined;
    const z = mapa.get(k);
    if (z) {
      stav.zasahu += 1;
      if (z.size === 0) return '';
      // Klient cte synchronne: predchozi adresa uz dosluhovala, kdyz si rika o dalsi.
      if (posledni) URL.revokeObjectURL(posledni);
      posledni = URL.createObjectURL(z.blob.slice(z.off, z.off + z.size));
      return posledni;
    }
    if (chybi.has(k)) {
      stav.zasahu_chybi += 1;
      return null;
    }
    mimo(k);
    return undefined;
  };
  window.__benilla_zasoba_ma = (adresa) => {
    const k = klic(adresa);
    if (k === null) return undefined;
    if (mapa.has(k)) {
      stav.zasahu += 1;
      return true;
    }
    if (chybi.has(k)) {
      stav.zasahu_chybi += 1;
      return false;
    }
    mimo(k);
    return undefined;
  };
  // Soubor ze zasoby nesel precist (poskozene uloziste): cely jeho kus pryc, priste se stahne.
  window.__benilla_zasoba_vadny = (adresa) => {
    const k = klic(adresa);
    const z = k === null ? undefined : mapa.get(k);
    if (!z) return;
    for (const [jiny, zaznam] of mapa) if (zaznam.blob === z.blob) mapa.delete(jiny);
    stav.chyba = 'vadny kus: ' + k;
    if (db && z.kus !== null) smazKusy([z.kus]).catch(() => {});
  };
  // Cteni, ktere nezdrzi snimek: slib s bajty souboru (`ArrayBuffer`), nebo `null`, kdyz soubor
  // neni. Ze zasoby, a co zasoba nezna, ze serveru. Klient tak cte soubory pro `AssetServer`
  // (modely, textury): synchronni cteni vyse stoji snimek desitky milisekund na kazdy novy model.
  // `?cteni=0` v adrese hak nezavede a klient cte po staru (pro porovnani).
  if (new URLSearchParams(location.search).get('cteni') !== '0') {
    window.__benilla_zasoba_cti = (adresa) => {
      const zeSite = () => sitovyFetch(adresa).then((odpoved) => {
        if (odpoved.status === 200) return odpoved.arrayBuffer();
        if (odpoved.status === 404) return null;
        throw new Error(`${adresa}: HTTP ${odpoved.status}`);
      });
      const k = klic(adresa);
      if (k === null) return zeSite();
      const z = mapa.get(k);
      if (z) {
        stav.zasahu += 1;
        if (z.size === 0) return Promise.resolve(new ArrayBuffer(0));
        // Ulozena kopie nejde precist: jeji kus pryc a soubor se vezme ze serveru.
        return z.blob.slice(z.off, z.off + z.size).arrayBuffer().catch(() => {
          window.__benilla_zasoba_vadny(adresa);
          return zeSite();
        });
      }
      if (chybi.has(k)) {
        stav.zasahu_chybi += 1;
        return Promise.resolve(null);
      }
      mimo(k);
      return zeSite();
    };
  }
  window.fetch = (vstup, init) => {
    if (typeof vstup === 'string' && (!init || !init.method || init.method === 'GET')) {
      const k = klic(vstup);
      if (k !== null) {
        const z = mapa.get(k);
        if (z) {
          stav.zasahu += 1;
          return Promise.resolve(new Response(z.blob.slice(z.off, z.off + z.size), { status: 200 }));
        }
        if (chybi.has(k)) {
          stav.zasahu_chybi += 1;
          return Promise.resolve(new Response(null, { status: 404 }));
        }
        mimo(k);
      }
    }
    return sitovyFetch(vstup, init);
  };
}

const pozadavek = (req) => new Promise((ok, zle) => {
  req.onsuccess = () => ok(req.result);
  req.onerror = () => zle(req.error);
});
const dokonceni = (tx) => new Promise((ok, zle) => {
  tx.oncomplete = () => ok();
  tx.onerror = () => zle(tx.error);
  tx.onabort = () => zle(tx.error || new Error('transakce zrusena'));
});

async function otevri(smazat) {
  if (!window.indexedDB) throw new Error('prohlizec nema IndexedDB');
  if (smazat) await pozadavek(indexedDB.deleteDatabase(DB));
  const req = indexedDB.open(DB, 1);
  req.onupgradeneeded = () => req.result.createObjectStore(SKLAD, { autoIncrement: true });
  db = await pozadavek(req);
  // Jina karta chce uloziste smazat nebo predelat: nedrzet ho.
  db.onversionchange = () => {
    db.close();
    db = null;
  };
  // Bez dotazu na uzivatele; kdyz prohlizec svoli, uloziste pri nedostatku mista nesmaze.
  if (navigator.storage && navigator.storage.persist) navigator.storage.persist().catch(() => {});
}

async function nactiKusy() {
  const sklad = db.transaction(SKLAD, 'readonly').objectStore(SKLAD);
  const [hodnoty, cisla] = await Promise.all([pozadavek(sklad.getAll()), pozadavek(sklad.getAllKeys())]);
  return cisla.map((id, i) => ({ id, blob: hodnoty[i].blob, soubory: hodnoty[i].soubory }));
}

async function smazKusy(cisla) {
  if (!cisla.length || !db) return;
  const tx = db.transaction(SKLAD, 'readwrite');
  const hotovo = dokonceni(tx);
  for (const id of cisla) tx.objectStore(SKLAD).delete(id);
  await hotovo;
  stav.smazano_kusu += cisla.length;
}

// Z ulozenych kusu vezme, co podle seznamu serveru jeste plati; vraci cisla kusu ke smazani.
function srovnej(kusy, platne) {
  const smazat = [];
  // Od nejnovejsiho: kdyz je soubor ulozeny dvakrat, plati novejsi kopie.
  kusy.sort((a, b) => b.id - a.id);
  for (const kus of kusy) {
    const zive = [];
    let zivych = 0;
    if (kus.blob instanceof Blob && Array.isArray(kus.soubory)) {
      for (const [k, znacka, off, size] of kus.soubory) {
        const p = platne.get(k);
        if (p && p[1] === size && p[2] === znacka && !mapa.has(k) && off + size <= kus.blob.size) {
          zive.push([k, off, size]);
          zivych += size;
        }
      }
    }
    if (!zive.length || zivych * 2 < kus.blob.size) {
      smazat.push(kus.id);
      continue;
    }
    stav.kusu += 1;
    for (const [k, off, size] of zive) mapa.set(k, { blob: kus.blob, off, size, kus: kus.id });
  }
  return smazat;
}

// Soubory z jednoho archivu maji stejnou znacku a meni se spolu; soubory Hero Defense kazdy zvlast.
// Kus drzi jen jednu skupinu, takze po zmene archivu odejdou cele kusy a nezbyva v nich odpad.
const skupina = (p) => (p[0].startsWith('/hd/') ? 'hd' : p[2]);

function serad(polozky) {
  const skupiny = new Map();
  for (const p of polozky) {
    const s = skupina(p);
    if (!skupiny.has(s)) skupiny.set(s, []);
    skupiny.get(s).push(p);
  }
  return [...skupiny.values()].flat();
}

// Ulozi jeden kus a zapise jeho soubory do mapy.
async function ulozKus(casti, soubory) {
  const blob = new Blob(casti);
  let ulozeny = blob;
  let id = null;
  if (db) {
    try {
      const tx = db.transaction(SKLAD, 'readwrite', { durability: 'relaxed' });
      const hotovo = dokonceni(tx);
      const pridano = pozadavek(tx.objectStore(SKLAD).add({ blob, soubory }));
      [id] = await Promise.all([pridano, hotovo]);
      // Blob z databaze lezi na disku, ten nas v pameti: dal se pouziva ten z disku.
      const zpet = await pozadavek(db.transaction(SKLAD, 'readonly').objectStore(SKLAD).get(id));
      if (zpet && zpet.blob instanceof Blob && zpet.blob.size === blob.size) ulozeny = zpet.blob;
    } catch (e) {
      console.warn('zasoba: ulozeni selhalo, soubory zustavaji jen v pameti:', e);
      stav.chyba = 'ulozeni: ' + (e && e.message || e);
      stav.rezim = 'pamet';
      db = null;
      id = null;
    }
  }
  stav.kusu += 1;
  for (const [k, , off, size] of soubory) mapa.set(k, { blob: ulozeny, off, size, kus: id });
}

// Stahne `polozky` jednim proudem a ulozi je. `postup(bajtu)` dostava, kolik bajtu souboru prislo.
async function stahni(polozky, postup) {
  const odpoved = await sitovyFetch('/data/__zasoba', {
    method: 'POST',
    cache: 'no-store',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ chci: polozky.map((p) => p[0]) }),
  });
  if (!odpoved.ok || !odpoved.body) throw new Error('proud zasoby: HTTP ' + odpoved.status);
  const ctecka = odpoved.body.getReader();
  const hlava = new Uint8Array(8);
  const pohled = new DataView(hlava.buffer);
  let hlavaMa = 0;
  let zbyva = 0;
  let casti = [];
  let soubory = [];
  let velikost = 0;
  let skup = null;
  let prislo = 0;
  const uloz = async () => {
    if (!soubory.length) return;
    const [c, s] = [casti, soubory];
    casti = [];
    soubory = [];
    velikost = 0;
    await ulozKus(c, s);
  };
  try {
    for (;;) {
      const { done, value } = await ctecka.read();
      if (done) break;
      let i = 0;
      while (i < value.length) {
        if (zbyva > 0) {
          const n = Math.min(zbyva, value.length - i);
          casti.push(value.subarray(i, i + n));
          velikost += n;
          zbyva -= n;
          i += n;
          prislo += n;
          if (zbyva === 0) stav.stazeno += 1;
          continue;
        }
        const n = Math.min(8 - hlavaMa, value.length - i);
        hlava.set(value.subarray(i, i + n), hlavaMa);
        hlavaMa += n;
        i += n;
        if (hlavaMa < 8) break;
        hlavaMa = 0;
        const polozka = polozky[pohled.getUint32(0, true)];
        const delka = pohled.getUint32(4, true);
        if (!polozka) throw new Error('proud zasoby: zaznam mimo zadost');
        if (delka === NENI) {
          chybi.add(polozka[0]);
          continue;
        }
        const s = skupina(polozka);
        if (velikost > 0 && (velikost >= KUS || s !== skup)) await uloz();
        skup = s;
        soubory.push([polozka[0], polozka[2], velikost, delka]);
        zbyva = delka;
        if (delka === 0) stav.stazeno += 1;
      }
      postup(prislo);
    }
  } finally {
    // Proud skoncil uprostred souboru: ten posledni je neuplny a do zasoby nepatri.
    if (zbyva > 0 && soubory.length) soubory.pop();
    stav.stazeno_bajtu += prislo;
    await uloz();
  }
  if (zbyva > 0 || hlavaMa > 0) throw new Error('proud zasoby skoncil predcasne');
}

const bajtu = (polozky) => polozky.reduce((soucet, p) => soucet + p[1], 0);
const schazi = (polozky) => polozky.filter((p) => !mapa.has(p[0]) && !chybi.has(p[0]));

// Stahne, co z `polozky` jeste schazi; pri vypadku to zkusi znovu od mista, kde skoncil.
async function dopln(polozky, postup) {
  const celkem = bajtu(schazi(polozky));
  for (let pokus = 1; ; pokus += 1) {
    const potreba = serad(schazi(polozky));
    if (!potreba.length) return true;
    const uz = celkem - bajtu(potreba);
    try {
      await stahni(potreba, (prislo) => postup(Math.min(celkem, uz + prislo), celkem));
    } catch (e) {
      console.warn(`zasoba: stahovani selhalo (pokus ${pokus} z ${POKUSU}):`, e);
      stav.chyba = 'stahovani: ' + (e && e.message || e);
      if (pokus >= POKUSU) return false;
      await new Promise((dal) => setTimeout(dal, 1000 * pokus));
    }
  }
}

// Pripravi zasobu pred startem klienta: nacte, co uz prohlizec ma, zepta se serveru, co je
// potreba, a stahne soubory, ktere klient chce pred startem. `postup(hotovo, celkem)` v bajtech;
// prvni volani rika, kolik se bude stahovat. Chyba zasoby hru nezastavi: klient si pak soubory
// vyzada jednotlive jako bez ni.
export async function priprav({ smazat = false, postup = () => {} } = {}) {
  try {
    const seznam = sitovyFetch('/data/__zasoba', { cache: 'no-store' }).then((odpoved) => {
      if (!odpoved.ok) throw new Error('seznam zasoby: HTTP ' + odpoved.status);
      return odpoved.json();
    });
    seznam.catch(() => {});
    let kusy = [];
    try {
      await otevri(smazat);
      kusy = await nactiKusy();
      stav.rezim = 'idb';
    } catch (e) {
      console.warn('zasoba: uloziste prohlizece neni k dispozici, soubory zustanou jen v pameti:', e);
      stav.chyba = 'uloziste: ' + (e && e.message || e);
      stav.rezim = 'pamet';
      db = null;
    }
    const manifest = await seznam;
    const platne = new Map(manifest.polozky.map((p) => [p[0], p]));
    const smazatKusy = srovnej(kusy, platne);
    smazKusy(smazatKusy).catch((e) => console.warn('zasoba: mazani starych kusu selhalo:', e));
    for (const k of manifest.chybi) chybi.add(k);
    stav.polozek = manifest.polozky.length;
    stav.mel = mapa.size;
    hacky();
    nacisto = manifest.polozky.slice(manifest.pred);
    stav.pozadi = schazi(nacisto).length ? 'ceka' : 'hotovo';
    const pred = manifest.polozky.slice(0, manifest.pred);
    postup(0, bajtu(schazi(pred)));
    await dopln(pred, postup);
  } catch (e) {
    console.warn('zasoba: bez zasoby, klient cte kazdy soubor zvlast:', e);
    stav.chyba = String(e && e.message || e);
  }
  return stav;
}

// Soubory, ktere klient pred startem nepotrebuje, na pozadi za behu hry.
export async function pozadi(postup = () => {}) {
  if (stav.pozadi !== 'ceka') return;
  stav.pozadi = 'bezi';
  postup(0, bajtu(schazi(nacisto)));
  stav.pozadi = (await dopln(nacisto, postup)) ? 'hotovo' : 'chyba';
}

// Klient (wasm) v ulozisti prohlizece. Mezipamet prohlizece ho stranke otevrene pres varovani o
// certifikatu neulozi a 20 MB by se stahovalo pri kazdem spusteni; Cache Storage ho ulozi i tam.
// Vraci odpoved pro prekladac: ulozeneho klienta, nebo klienta ze site, ktery se soubezne uklada
// na priste. `null` znamena, ze to tudy nejde, a stranka si klienta stahne obycejne.
// `postup(prislo, celkem, vaha, hotovo)` v bajtech po rozbaleni; `vaha` je, kolik jde po siti.
const KLIENT = 'hd-klient';
let klientUlozeny = false;

export async function klient(adresa, postup) {
  if (!window.caches) return null;
  // Jen hlavicky: jak je klient na serveru velky a kdy se zmenil.
  const hlava = await sitovyFetch(adresa, { method: 'HEAD', cache: 'no-store' });
  const velikost = Number(hlava.headers.get('X-Hd-Velikost')) || 0;
  const zmenen = hlava.headers.get('Last-Modified');
  if (!hlava.ok || !velikost || !zmenen) return null;
  const klicKlienta = new URL(`${adresa}?z=${encodeURIComponent(`${zmenen}/${velikost}`)}`, location.href).href;
  const sklad = await caches.open(KLIENT);
  const ulozeny = await sklad.match(klicKlienta);
  if (ulozeny) {
    klientUlozeny = true;
    stav.klient = 'z uloziste';
    postup(velikost, velikost, 0, true);
    return ulozeny;
  }
  const odpoved = await sitovyFetch(adresa, { cache: 'no-store' });
  if (!odpoved.ok || !odpoved.body) return odpoved;
  const zabaleno = Boolean(odpoved.headers.get('Content-Encoding'));
  const vaha = (zabaleno && Number(odpoved.headers.get('Content-Length'))) || velikost;
  let prislo = 0;
  const pocitadlo = new TransformStream({
    transform(kus, dal) {
      prislo += kus.byteLength;
      postup(prislo, velikost, vaha, false);
      dal.enqueue(kus);
    },
    flush() {
      postup(velikost, velikost, vaha, true);
    },
  });
  const [proPreklad, proSklad] = odpoved.body.pipeThrough(pocitadlo).tee();
  const hlavicky = { 'Content-Type': 'application/wasm' };
  stav.klient = 'ze site';
  sklad.put(klicKlienta, new Response(proSklad, { headers: hlavicky })).then(async () => {
    // Starsi klienti pryc: v ulozisti ma byt jen ten, ktery server prave vydava.
    for (const jiny of await sklad.keys()) if (jiny.url !== klicKlienta) await sklad.delete(jiny);
    stav.klient = 'ze site, ulozen';
  }).catch((e) => {
    console.warn('zasoba: klient se neulozil, priste se stahne znovu:', e);
    stav.klient = 'ze site, neulozen';
  });
  return new Response(proPreklad, { headers: hlavicky });
}

// Ulozeny klient nesel prelozit: pryc s nim. Vraci, jestli tu nejaky byl (a ma cenu to zkusit
// znovu ze site).
export async function zahodKlienta() {
  const byl = klientUlozeny;
  klientUlozeny = false;
  await caches.delete(KLIENT).catch(() => {});
  return byl;
}

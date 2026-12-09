// Regresni zkouska klienta v prohlizeci: odehraje bez okna jednu celou hru Hero Defense a rekne,
// jestli prosla. Popis kroku, co ktery overuje a co je k tomu potreba: docs/WEB_ZKOUSKA.md.
// Potrebuje jen Node 22+ a Chrome; hru ovlada pres web/zkouska.mjs.
//
//   node web/zkousky/hra.mjs
//       server stranky na tomto pocitaci (http://127.0.0.1:8090/), ucet hdtest, hrdina Hdvalecnik
//   node web/zkousky/hra.mjs --adresa https://<server>/ --ucet zkouska --heslo-soubor <soubor> --hrdina Zkousec --novy-hrdina
//       server s prihlasenim (hosting, server pro kamarady): vyplni formular, zalozi hrdinu a hraje
//   node web/zkousky/hra.mjs --vyhodnot <log> [--hrdina <jmeno>]
//       jen znovu vyhodnoti log z drivejsiho behu
//
// Prepinace:
//   --adresa <url>         stranka s klientem; vychozi http://127.0.0.1:8090/
//   --ucet <jmeno>         herni ucet s pravy spravce hry (prikazy DEV;...); vychozi hdtest
//   --heslo <heslo>        heslo pro prihlaseni adresou (jen server na tomto pocitaci); vychozi hdtest
//   --heslo-soubor <soubor> heslo pro prihlaseni formularem: prvni radek souboru. Heslo se do logu
//                          ani do prikazove radky prohlizece nedostane.
//   --hrdina <jmeno>       hrdina, se kterym se hraje; vychozi Hdvalecnik
//   --novy-hrdina          hrdinu nejdriv zalozi v menu (kliknutim) a do hry vejde tlacitkem Hrat
//   --start <s>            sekunda, ve ktere zacne hra (vstup do lobby). Vychozi 40, s formularem
//                          nebo novym hrdinou 90. Kdyz hrdina neni ve svete 30 s predem (pomale
//                          stahovani), zkouska pocka a vsechny dalsi kroky o tu dobu posune.
//   --jmeno <jmeno>        jmeno behu = jmena souboru; vychozi hra
//   --vystup <slozka>      kam ulozit log, snimky a vysledek; vychozi %TEMP%\hd-web-zkouska
//   --profil <slozka>      profil prohlizece; vychozi %TEMP%\hd-web-zkouska-profil
//   --bez-shaderu          pred behem smaze z profilu ulozene prelozene shadery (hrac hraje poprve)
//   --dotaz "&shadery=0"   pripona adresy stranky (vypinace oprav: shadery=0, cteni=0, zasoba=smaz)
//   --zaseku <n>           kolik snimku nad 50 ms smi byt ve 160 s hry; vychozi 3
//   --boj                  hrdina za vln 1 az 9 beha kolem sve jednotky uprostred boje, otaci
//                          se a rozhlizi mysi (misto ctyr kratkych podrzeni klaves). Hleda
//                          propady snimku pri pohybu a zmenach pohledu.
//                          Nesmrtelnost spravce hry (.cheat god on) ho pred hrou neochrani
//                          uplne: kolem 8. vlny obvykle padne a do konce kola lezi.
//   --daleko               s --boj: hrdina postavi sest jednotek za behu rovne a boj vede asi
//                          90 yd od hradu, kde pri behani prechazi hranici dlazdic terenu.
//                          Hlida, ze klient pri tom teren neuvolnuje a nenacita znovu.
//   --propadu <n>          kolik pulsekund smi spadnout pod 60 % medianu snimku za sekundu;
//                          vychozi 6
//   --ticho <ms>           kolik ticha smi zaznit pri nacitaci obrazovce vstupu do sveta;
//                          vychozi 100
//   --chrome <cesta>       jiny Chrome nebo Edge
//   -- <dalsi>             vse za dvema pomlckami jde beze zmeny do web/zkouska.mjs
//
// Konci kodem 0 (prosla), 1 (neprosla) nebo 2 (zkouska se nepustila).
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const zde = dirname(fileURLToPath(import.meta.url));
const oddelovac = process.argv.indexOf('--');
const moje = oddelovac > 0 ? process.argv.slice(0, oddelovac) : process.argv;
const dalsi = oddelovac > 0 ? process.argv.slice(oddelovac + 1) : [];
const arg = (jmeno, vychozi) => {
  const i = moje.indexOf('--' + jmeno);
  return i > 0 ? moje[i + 1] : vychozi;
};
const ma = (jmeno) => moje.includes('--' + jmeno);
const konec = (kod, zprava) => {
  if (zprava) console.error(zprava);
  process.exit(kod);
};

const adresa = arg('adresa', 'http://127.0.0.1:8090/');
const ucet = arg('ucet', 'hdtest');
const hesloSoubor = arg('heslo-soubor', '');
const hrdina = arg('hrdina', 'Hdvalecnik');
const novyHrdina = ma('novy-hrdina');
const formular = hesloSoubor !== '';
const start = Number(arg('start', formular || novyHrdina ? '90' : '40'));
const jmeno = arg('jmeno', 'hra');
const vystup = resolve(arg('vystup', join(tmpdir(), 'hd-web-zkouska')));
const profil = resolve(arg('profil', join(tmpdir(), 'hd-web-zkouska-profil')));
const limitZaseku = Number(arg('zaseku', '3'));
const limitPropadu = Number(arg('propadu', '6'));
const limitTicha = Number(arg('ticho', '100'));
const boj = ma('boj');
const daleko = ma('daleko');
const jenVyhodnotit = arg('vyhodnot', '');

// Okno ma pevnou velikost: souradnice kliknuti v menu plati jen pro ni.
const SIRKA = 1917;
const VYSKA = 915;
// Menu Hero Defense (glue/HeroDefenseGlue v modulu serveru) v okne 1917x915. Kdyz se menu zmeni,
// precist nove souradnice ze snimku <jmeno>-24.png (levy horni roh je 0,0).
const MENU = {
  hrdinove: [335, 218],
  novyHrdina: [335, 657],
  poleJmena: [396, 718],
  vytvorit: [1568, 435],
  hrat: [1557, 637],
};
// Kolik vln zkouska pusti a po kolika sekundach.
const VLN = 9;
const PO = 12;

// Stav stranky jednim vyrazem: zasoba souboru, preklad shaderu mimo snimek, odezva a ukazatel v rohu.
const STAV = `JSON.stringify({ zkouska: 'stav', zasoba: ((s) => (s ? { polozek: s.polozek, mel: s.mel, stazeno: s.stazeno, pozadi: s.pozadi, zasahu: s.zasahu, mimo: s.mimo, chyba: s.chyba, mimo_klice: (s.mimo_klice || []).slice(0, 20) } : null))(window.__benilla_zasoba_stav), shadery: window.__benilla_pipeline ? window.__benilla_pipeline.stav : null, ping: window.__benilla_ping_ms ?? null, ukazatel: (document.getElementById('mereni') || {}).textContent || null })`;

// Radky, ktere v logu jsou i u hry, ktera prosla.
const ZNAME_CHYBY = [
  /favicon\.ico/,
  // Klik mysi ve skrytem okne: prohlizec neumi presunout kurzor.
  /could not set cursor position/,
];

// Vyjimky stranky, ktere jsou i u hry, ktera prosla.
const ZNAME_VYJIMKY = [
  // Rozhlizeni mysi (--boj): klient si pri drzenem tlacitku rekne o zamek kurzoru a skryty Chrome
  // ho neda. Pohled se otaci i bez nej.
  /WrongDocumentError: The root document of this element is not valid for pointer lock/,
];

// ---------------------------------------------------------------------------------------------
// Vyhodnoceni logu
// ---------------------------------------------------------------------------------------------

function vyhodnot(logCesta, kodZkousky) {
  const text = readFileSync(logCesta, 'utf8');
  const radky = text.split(/\r?\n/).map((r) => {
    const m = /^\s*([0-9]+\.[0-9])\s(.*)$/.exec(r);
    return m ? { s: Number(m[1]), t: m[2] } : { s: null, t: r };
  });
  const najdi = (vzor, od = 0) => {
    for (const r of radky) {
      if (r.s !== null && r.s < od) continue;
      const m = vzor.exec(r.t);
      if (m) return { s: r.s, m };
    }
    return null;
  };
  const vsechny = (vzor) => radky.filter((r) => vzor.test(r.t));
  const vysledky = [];
  const zapis = (stav, co, podrobnosti) => vysledky.push({ stav, co, podrobnosti });
  const over = (ok, co, podrobnosti) => zapis(ok ? 'OK' : 'CHYBA', co, podrobnosti);

  // 1. Zkouska dobehla do konce.
  const dobehla = najdi(/^\[zkouska\] sit: \d+ odpovedi, /);
  over(dobehla !== null && (kodZkousky === null || kodZkousky === 0), 'zkouska dobehla',
    dobehla ? `${dobehla.s.toFixed(0)} s` : 'log konci drive, nez mel (spadl prohlizec nebo zkouska)');

  // 2. Stranka nespadla a nevyhodila vyjimku.
  const pady = vsechny(/^\[PAD\]|^\[VYJIMKA\]|panicked at|RuntimeError: unreachable/).filter((r) => !ZNAME_VYJIMKY.some((z) => z.test(r.t)));
  over(pady.length === 0, 'stranka bez padu a vyjimek',
    pady.length ? `${pady.length}x, prvni: ${pady[0].t.slice(0, 160)}` : '');

  // 3. Prohlizec ma grafickou kartu pro WebGPU.
  const gpu = najdi(/^\[zkouska\] WebGPU (.*)$/);
  over(gpu !== null && gpu.m[1].startsWith('adapter:'), 'WebGPU', gpu ? gpu.m[1].trim() : 'radek chybi');

  // 4. Prihlaseni a vstup do sveta s hrdinou. Zkouska na nej ceka (--cekej), kroky hry jdou az po nem.
  const svet = najdi(/net: in world as (\S+)/);
  over(svet !== null && svet.m[1].toLowerCase() === hrdina.toLowerCase(), 'prihlaseni a vstup do sveta',
    svet ? `${svet.m[1]} v ${svet.s} s` : 'hrdina se do sveta nedostal (ucet, heslo, hrdina, menu, bezi herni server?)');
  const odSveta = svet ? svet.s : 0;

  // 5. Predehrati shaderu pri nacitani.
  const predehrati = najdi(/pipeline warm: menagerie up \((\d+) variants/);
  over(predehrati !== null, 'predehrati shaderu', predehrati ? `${predehrati.m[1]} variant` : 'radek "pipeline warm: menagerie up" chybi');

  // 6. Lobby a start hry.
  const hra = najdi(/server says — .*Hra zacina! Tvoje arena: (\d+)/, odSveta);
  over(hra !== null, 'lobby a start hry', hra ? `arena ${hra.m[1]} v ${hra.s} s` : 'server nenapsal "Hra zacina!" (lobby, prava uctu, jina rozehrana hra?)');

  // 7. Volba rasy.
  const rasa = najdi(/server says — .*Stavis za rasu (\w+)/, hra ? hra.s : odSveta);
  over(rasa !== null, 'volba rasy', rasa ? `${rasa.m[1]} v ${rasa.s} s` : 'server nenapsal "Stavis za rasu"');

  // 8. Vlny: souhrn posledni vlny od serveru.
  const vlny = vsechny(/server says — (\|c[0-9a-f]{8})?Vlna \d+ \(/).map((r) => Number(/Vlna (\d+) \(/.exec(r.t)[1]));
  const posledniVlna = vlny.length ? Math.max(...vlny) : 0;
  const souhrn = najdi(new RegExp(`server says — .*(Vlna ${posledniVlna} \\(.*)$`));
  over(posledniVlna >= VLN, `vlny 1 az ${VLN}`, posledniVlna ? `${souhrn ? souhrn.m[1].replace(/\|r$/, '').slice(0, 100) : ''}` : 'souhrn vlny od serveru neprisel');

  // Stav stranky pred hrou a po ni.
  const stavy = vsechny(/^\[zkouska\] js .* => \{"zkouska":"stav"/).map((r) => {
    try { return JSON.parse(r.t.slice(r.t.lastIndexOf(' => {"zkouska":"stav"') + 4)); } catch { return null; }
  }).filter(Boolean);
  const pred = stavy[0] || null;
  const po = stavy[stavy.length - 1] || null;

  // 9. Zasoba souboru: klient nema cist soubory ze serveru po jednom.
  if (!po || !po.zasoba) {
    zapis('CHYBA', 'zasoba souboru', 'stav zasoby v logu chybi');
  } else if (po.zasoba.chyba) {
    zapis('CHYBA', 'zasoba souboru', `chyba: ${String(po.zasoba.chyba).slice(0, 120)}`);
  } else if (po.zasoba.mimo > 0 && pred && pred.zasoba && pred.zasoba.pozadi === 'hotovo') {
    zapis('CHYBA', 'zasoba souboru', `${po.zasoba.mimo} souboru mimo zasobu: ${po.zasoba.mimo_klice.slice(0, 5).join(', ')}`);
  } else if (po.zasoba.mimo > 0) {
    zapis('POZOR', 'zasoba souboru', `${po.zasoba.mimo} souboru mimo zasobu, ale zasoba se pri hre jeste stahovala (pozadi: ${pred && pred.zasoba ? pred.zasoba.pozadi : '?'}); zopakovat se stejnym profilem`);
  } else {
    zapis('OK', 'zasoba souboru', `${po.zasoba.zasahu} cteni ze zasoby, mimo 0, stazeno ${(po.zasoba.stazeno / 1048576).toFixed(0)} MB, pozadi ${po.zasoba.pozadi}`);
  }

  // 10. Preklad shaderu mimo snimek.
  if (!po) {
    zapis('CHYBA', 'preklad shaderu mimo snimek', 'stav v logu chybi');
  } else if (!po.shadery) {
    zapis('-', 'preklad shaderu mimo snimek', 'vypnuty (?shadery=0 nebo prohlizec bez createRenderPipelineAsync)');
  } else {
    const s = po.shadery;
    over(s.selhalo === 0 && s.spusteno > 0 && s.spusteno - s.hotovo <= 3, 'preklad shaderu mimo snimek', `spusteno ${s.spusteno}, hotovo ${s.hotovo}, selhalo ${s.selhalo}`);
  }

  // 11. Ukazatel snimku a odezvy.
  if (!po) {
    zapis('CHYBA', 'ukazatel snimku a odezvy', 'stav v logu chybi');
  } else if (po.ukazatel === null && /[?&]mereni=0/.test(text.slice(0, 4000) + adresa + arg('dotaz', ''))) {
    zapis('-', 'ukazatel snimku a odezvy', 'schovany (?mereni=0)');
  } else {
    over(typeof po.ping === 'number' && po.ping > 0 && /^\d+ fps · \d+ ms/.test(po.ukazatel || ''), 'ukazatel snimku a odezvy',
      `"${po.ukazatel}", odezva ${po.ping} ms`);
  }

  // 12. Zaseky: snimky delsi nez 50 ms v merenem useku hry.
  const zaseky = najdi(/^\[zkouska\] zaseky (\d+)-(\d+) s: (\d+) snimku nad (\d+) ms, dohromady ([0-9.]+) s z ([0-9.]+) s \((\d+) snimku/);
  if (!zaseky) {
    zapis('CHYBA', 'zaseky', 'vysledek mereni v logu chybi');
  } else {
    const pocet = Number(zaseky.m[3]);
    const delky = radky.map((r) => /^\s+v [0-9.]+ s: (\d+) ms \(prace (\d+) ms\)/.exec(r.t)).filter(Boolean).map((m) => Number(m[1]));
    const snimku = Number(zaseky.m[7]);
    const doba = Number(zaseky.m[6]);
    over(pocet <= limitZaseku, 'zaseky', `${pocet} snimku nad ${zaseky.m[4]} ms za ${doba.toFixed(0)} s (smi byt ${limitZaseku})`
      + (delky.length ? `, nejdelsi ${Math.max(...delky)} ms` : '') + `, prumer ${(snimku / doba).toFixed(0)} snimku za sekundu`);
  }

  // 13. Propady snimku: pulsekundy, ve kterych ukazatel v rohu stranky spadne pod 60 % medianu.
  // Jednotlivy snimek pri nich muze byt kratky (pod 50 ms), takze je bod Zaseky nevidi.
  const pulsekundy = najdi(/^\[zkouska\] pulsekundy \d+-\d+ s: median (\d+) snimku za sekundu, nejnizsi (\d+) v ([0-9.]+) s, pod (\d+) \([^)]*\) (\d+) z (\d+) pulsekund/);
  if (!pulsekundy) {
    zapis('CHYBA', 'propady snimku', 'vysledek mereni v logu chybi');
  } else {
    const propadu = Number(pulsekundy.m[5]);
    over(propadu <= limitPropadu, 'propady snimku', `${propadu} z ${pulsekundy.m[6]} pulsekund pod ${pulsekundy.m[4]} snimku za sekundu (smi byt ${limitPropadu}), `
      + `median ${pulsekundy.m[1]}, nejnizsi ${pulsekundy.m[2]} v ${pulsekundy.m[3]} s`);
  }

  // 14. Teren za hry: dlazdice, kterou klient uvolnil a pak nacetl znovu, stoji v prohlizeci
  // 25 az 40 ms jednoho snimku (stavba kolize) a chodi jich cela rada najednou. Klient kazdou
  // takovou zapise; stavby kolize v merenem useku jsou pro srovnani (patri k nim i prvni nacteni).
  const znovu = vsechny(/terrain: tile \(\d+, \d+\) reloads after its release/);
  const stavby = zaseky ? vsechny(/browser collider build exceeded/).filter((r) => r.s !== null && r.s >= Number(zaseky.m[1]) && r.s <= Number(zaseky.m[2])).length : 0;
  over(znovu.length === 0, 'teren za hry', `${znovu.length} dlazdic nacteno znovu po uvolneni`
    + (znovu.length ? `, prvni v ${znovu[0].s} s` : '') + `, ${stavby} staveb kolize terenu v merenem useku`);

  // 15. Zvuk pri nacitaci obrazovce vstupu do sveta: hudba menu pres ni hraje dal a nesmi se trhat.
  // Klient po dobu obrazovky micha dopredu a na konci napise, kolik ticha pri tom zaznelo.
  const drzeni = najdi(/audio: held mix [^—]*— (\d+) underrun\(s\), (\d+) ms of silence while held/);
  if (drzeni) {
    over(Number(drzeni.m[2]) <= limitTicha, 'zvuk pri nacitani', `${drzeni.m[2]} ms ticha v ${drzeni.m[1]} vypadcich (smi byt ${limitTicha} ms)`);
  } else if (najdi(/glue music: \S+ — /)) {
    zapis('CHYBA', 'zvuk pri nacitani', 'hudba menu hrala, ale radek "audio: held mix ..." v logu chybi');
  } else {
    zapis('-', 'zvuk pri nacitani', 'hudba menu nehrala, neni co merit');
  }

  // 16. Chyby klienta a site, ktere u prosle hry nejsou.
  const chyby = vsechny(/^\[log\] ERROR |^\[log:error\]|^\[error\]|^\[sit\] /).filter((r) => !ZNAME_CHYBY.some((z) => z.test(r.t)));
  over(chyby.length === 0, 'chyby klienta a site',
    chyby.length ? `${chyby.length}x, prvni: ${chyby[0].t.slice(0, 170)}` : '');

  const pruchod = vysledky.every((v) => v.stav !== 'CHYBA');
  const tabulka = vysledky.map((v) => `  ${v.stav.padEnd(6)}${v.co.padEnd(30)}${v.podrobnosti || ''}`).join('\n');
  return { pruchod, tabulka, chyb: vysledky.filter((v) => v.stav === 'CHYBA').length, celkem: vysledky.length };
}

function vypis(logCesta, kodZkousky) {
  const v = vyhodnot(logCesta, kodZkousky);
  const hlava = `Regresni zkouska klienta v prohlizeci: ${jmeno} (hrdina ${hrdina})`;
  const pata = v.pruchod ? `VYSLEDEK: PROSLA (${v.celkem} bodu)` : `VYSLEDEK: NEPROSLA (${v.chyb} z ${v.celkem} bodu)`;
  const zprava = `${hlava}\n${v.tabulka}\n${pata}\n`;
  console.log(zprava);
  return { ...v, zprava };
}

if (jenVyhodnotit) {
  if (!existsSync(jenVyhodnotit)) konec(2, `Log ${jenVyhodnotit} neexistuje.`);
  process.exit(vypis(jenVyhodnotit, null).pruchod ? 0 : 1);
}

// ---------------------------------------------------------------------------------------------
// Beh zkousky
// ---------------------------------------------------------------------------------------------

if (Number(process.versions.node.split('.')[0]) < 22) konec(2, `Zkouska potrebuje Node 22 nebo novejsi (tento je ${process.versions.node}).`);
if (!/^[A-Za-z]{2,12}$/.test(hrdina)) konec(2, 'Jmeno hrdiny (--hrdina) ma byt 2 az 12 pismen bez diakritiky.');
if (!/^[A-Za-z0-9]{1,16}$/.test(ucet)) konec(2, 'Jmeno uctu (--ucet) ma byt 1 az 16 pismen a cislic.');
if (formular && !existsSync(hesloSoubor)) konec(2, `Soubor s heslem ${hesloSoubor} neexistuje.`);
const mistni = /^http:\/\/(127\.0\.0\.1|localhost)(:\d+)?\//.test(adresa);
if (!formular && !mistni) konec(2, 'Prihlaseni adresou jde jen na serveru stranky na tomto pocitaci. Pro server s prihlasenim pridej --heslo-soubor <soubor>.');
const chrome = arg('chrome', 'C:/Program Files/Google/Chrome/Application/chrome.exe');
if (!existsSync(chrome)) konec(2, `Chrome neni v ${chrome}; cestu k Chrome nebo Edge rekne --chrome <cesta>.`);
try {
  const odpoved = await fetch(adresa, { signal: AbortSignal.timeout(8000) });
  if (odpoved.status !== 200) konec(2, `Stranka ${adresa} odpovida ${odpoved.status} (na serveru s prihlasenim neni adresa tohoto pocitace povolena?).`);
} catch (e) {
  konec(2, `Stranka ${adresa} neodpovida (${e.cause ? e.cause.code || e.cause.message : e.message}). Bezi server stranky? Je adresa tohoto pocitace povolena?`);
}

mkdirSync(vystup, { recursive: true });
if (ma('bez-shaderu')) {
  for (const slozka of ['Default/DawnWebGPUCache', 'Default/DawnGraphiteCache', 'Default/GPUCache', 'GPUPersistentCache', 'ShaderCache', 'GrShaderCache', 'GraphiteDawnCache']) {
    rmSync(join(profil, slozka), { recursive: true, force: true });
  }
}

const log = join(vystup, `${jmeno}.log`);
const snimek = join(vystup, `${jmeno}.png`);
const kroky = [];
const prikaz = (s, lua) => kroky.push('--klavesa', `Enter@${s}`, '--text', `${lua}@${s + 0.3}`, '--klavesa', `Enter@${s + 1}`);
const hd = (zprava) => `SendAddonMessage("HD","${zprava}","PARTY")`;

// Prihlaseni.
let url = adresa;
if (formular) {
  // Formular stranky: jmeno uctu a heslo se pisou jako od hrace. Hrdinu, ktery uz existuje,
  // vybere stranka sama (`char`), takze se menu preskoci.
  const vyber = novyHrdina ? '' : `window.__benilla_env.char = '${hrdina}'; `;
  kroky.push('--js', `(() => { ${vyber}document.getElementById('ucet').focus(); return 'pole uctu'; })()@4`);
  kroky.push('--text', `${ucet}@4.3`);
  kroky.push('--js', `(() => { document.getElementById('heslo').focus(); return 'pole hesla'; })()@6`);
  kroky.push('--text-soubor', `${hesloSoubor}@6.3`);
  kroky.push('--klavesa', 'Enter@8');
} else {
  // Server na tomto pocitaci bere ucet z adresy (jen pro zkousky).
  url += `?user=${encodeURIComponent(ucet)}&pass=${encodeURIComponent(arg('heslo', 'hdtest'))}`;
  if (!novyHrdina) url += `&char=${hrdina}`;
}
const dotaz = arg('dotaz', '');
if (dotaz) url += (url.includes('?') ? '&' : '?') + dotaz.replace(/^[?&]/, '');

// Zalozeni hrdiny v menu a vstup do hry tlacitkem Hrat.
const snimky = [];
if (novyHrdina) {
  const klik = (kam, s) => kroky.push('--klik', `${kam[0]},${kam[1]}@${s}`);
  // Menu musi byt hotove driv, nez se do nej klika: prvni klik je 10 s po jeho ohlaseni.
  kroky.push('--cekej', 'net: parked at character select@16');
  snimky.push(24, 46);
  klik(MENU.hrdinove, 26);
  klik(MENU.novyHrdina, 30);
  klik(MENU.poleJmena, 36);
  kroky.push('--text', `${hrdina}@37`);
  klik(MENU.vytvorit, 41);
  klik(MENU.hrat, 52);
}

// Hra. Casy jsou od sekundy `start`; hrdina musi byt ve svete aspon 30 s predem (dotahne se
// zasoba, prelozi shadery), jinak se vsechno dalsi posune.
const S = start;
kroky.push('--cekej', `net: in world as@${S - 30}`);
prikaz(S, '/run HeroDefenseLobbyMain:Click()'); // vstup do lobby
prikaz(S + 5, '/run HeroDefenseLobbyMain:Click()'); // start hry
prikaz(S + 10, `/run ${hd('P;0')}`); // prvni karta nabidky ras (Human)
prikaz(S + 15, `/run ${hd('P;0')}`); // prvni karta nabidky kouzel hrdiny
// S --boj trva stavba a psani prikazu dele, vse po ni je o P sekund pozdeji.
const P = boj ? 24 : 0;
if (boj && daleko) {
  // Zlato a sest jednotek v rade: casovac stavi kazdych 0,7 s dalsi linii pred hrdinu, ktery pri
  // tom bezi rovne (na zacatku hry trojnasobnou rychlosti, asi 90 yd). Skonci daleko od hradu a pri
  // behani za vln prechazi hranici, na ktere klient meni radu dlazdic terenu.
  prikaz(S + 20, `/run ${hd('DEV;gold')} local t,i,f=0,0,CreateFrame("Frame") f:SetScript("OnUpdate",function(s,e) t=t+e if t>0.7 and i<6 then t=0 SendAddonMessage("HD","DEV;build;"..i,"PARTY") i=i+1 end end)`);
  kroky.push('--drz', `KeyW,4.4@${S + 21.5}`);
  prikaz(S + 34, '.cheat god on');
} else if (boj) {
  // Zlato a stavba na miste: casovac v klientovi zkusi kazdych 0,35 s dalsi linii a hrdina se
  // pri tom otoci dokola (klavesa A). Server stavi na pole, kde hrdina stoji, takze se postavi
  // jen prvni jednotka a dalsich pet pokusu skonci hlaskou "pole uz je obsazene". Hrdina pak
  // beha kolem ni a boj ma pred sebou. Ponechano tak, jak se merilo (changelog 39 v modulu
  // serveru); sest jednotek stavi --daleko.
  prikaz(S + 20, `/run ${hd('DEV;gold')} local t,i,f=0,0,CreateFrame("Frame") f:SetScript("OnUpdate",function(s,e) t=t+e if t>0.35 and i<6 then t=0 SendAddonMessage("HD","DEV;build;"..i,"PARTY") i=i+1 end end)`);
  kroky.push('--drz', `KeyA,2.3@${S + 21.5}`);
  // Nesmrtelnost (prikaz spravce hry), aby hrdina uprostred vlny vydrzel behat co nejdele.
  prikaz(S + 34, '.cheat god on');
} else {
  prikaz(S + 20, `/run ${hd('DEV;gold')} ${hd('DEV;build;0')}`); // zlato a jednotka pred hrdinou
}
// Vlny 1 az 9 po 12 s: casovac bezi v klientovi, aby se do chatu nemuselo psat devetkrat.
prikaz(S + 26 + P / 2, `/run local t,i,f=0,0,CreateFrame("Frame") f:SetScript("OnUpdate",function(s,e) t=t+e if t>${PO} and i<${VLN} then t=0 i=i+1 SendAddonMessage("HD","DEV;jump;"..i,"PARTY") end end)`);
// Otaceni a chuze za boje. S --boj hrdina po celou dobu vln beha tam a zpet uprostred boje,
// otaci se a rozhlizi mysi.
if (boj) {
  kroky.push('--pohyb', `${S + 36 + P},${S + 148 + P}`);
} else {
  kroky.push('--drz', `KeyA,1.2@${S + 60}`, '--drz', `KeyD,1.2@${S + 72}`, '--drz', `KeyW,2@${S + 84}`, '--drz', `KeyA,2@${S + 96}`);
}
// Presun do areny a zpet do hradu.
prikaz(S + 156 + P, `/run ${hd('DEV;tp;arena')}`);
kroky.push('--drz', `KeyD,1.5@${S + 168 + P}`);
prikaz(S + 176 + P, `/run ${hd('DEV;tp;castle')}`);
kroky.push('--drz', `KeyA,1.5@${S + 188 + P}`);
// Konec hry bez zapisu do zebricku; jinak by rozehrana hra zustala na serveru.
prikaz(S + 206 + P, `/run ${hd('DEV;end')}`);
kroky.push('--js', `${STAV}@${S - 4}`, '--js', `${STAV}@${S + 211 + P}`);
snimky.push(S - 2, S + 30 + P, S + 80 + P, S + 130 + P, S + 175 + P);

const argumenty = [
  join(zde, '..', 'zkouska.mjs'),
  '--url', url, '--chrome', chrome, '--profil', profil,
  '--sirka', String(SIRKA), '--vyska', String(VYSKA),
  '--sekund', String(S + 222 + P), '--log', log, '--snimek', snimek,
  '--snimky', snimky.join(','),
  '--zaseky', `${S + 44 + P},${S + 204 + P}`,
  ...kroky, ...dalsi,
];
console.log(`Zkouska bezi ${S + 222 + P} s (${adresa}, ucet ${ucet}, hrdina ${hrdina}${novyHrdina ? ', zaklada se v menu' : ''}${boj ? `, hrdina beha v boji${daleko ? ' daleko od hradu' : ''}` : ''}). Log: ${log}`);
const beh = spawnSync(process.execPath, argumenty, { stdio: 'inherit' });
if (beh.error) konec(2, `Zkouska se nepustila: ${beh.error.message}`);

const v = vypis(log, beh.status);
const vysledek = join(vystup, `${jmeno}.vysledek.txt`);
writeFileSync(vysledek, v.zprava);
console.log(`Log:      ${log}`);
console.log(`Snimky:   ${snimek.replace(/\.png$/, '')}-<sekunda>.png (${snimky.join(', ')}) a ${snimek} z konce`);
console.log(`Vysledek: ${vysledek}`);
process.exit(v.pruchod ? 0 : 1);

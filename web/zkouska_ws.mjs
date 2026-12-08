// Klient WebSocketu pro ladici spojeni web/zkouska.mjs se skrytym Chrome (protokol DevTools).
// Bez zavislosti, jen node:http.
//
// Proc ne vestaveny WebSocket Node: ten si s Chrome domluvi kompresi zprav (permessage-deflate)
// a zpravu, ktera ma po rozbaleni vic nez 4 MB, odmitne ("Max decompressed message size exceeded")
// a spojeni zavre (kod 1006). Overeno 8. 12. 2026 v Node 24.14.1 (undici 7.24.4): 3 MB projde,
// 5 MB ne. Chrome takove zpravy posila bezne: profil procesoru na konci mereni zaseku
// (Profiler.stop), snimek vetsiho okna (Page.captureScreenshot), dlouhy vysledek --js. Zkouska po
// zavrenem spojeni nedostala zadnou odpoved ani radek konzole a visela; hra na serveru zustala
// rozehrana, protoze DEV;end uz nebylo cim poslat.
//
// Tento klient kompresi nenabizi a velikost zprav neomezuje (zmereno: 64 MB projde).
// Umi jen to, co zkouska potrebuje: adresu ws://, textove zpravy, onopen, onmessage, onerror,
// onclose, addEventListener, send a close. Odpoved serveru na klic (Sec-WebSocket-Accept)
// neoveruje: pripojuje se jen k Chrome na tomto pocitaci.
import { randomBytes } from 'node:crypto';
import { request } from 'node:http';

const TEXT = 1;
const ZAVRENI = 8;
const PING = 9;
const PONG = 10;

export class WebSocketBezKomprese {
  constructor(adresa) {
    this.url = String(adresa);
    // 0 pripojuje se, 1 otevreno, 2 zavira se, 3 zavreno (jako u WebSocketu v prohlizeci).
    this.readyState = 0;
    this.onopen = null;
    this.onmessage = null;
    this.onerror = null;
    this.onclose = null;
    this._posluchaci = { open: [], message: [], error: [], close: [] };
    // Prijata data, ktera jeste nedala cely ramec, a kolik jich je.
    this._kusy = [];
    this._mam = 0;
    // Delka rozpracovaneho ramce vcetne hlavicky (0 = hlavicka jeste neni prectena) a delka hlavicky.
    this._ramecDelka = 0;
    this._hlavickaDelka = 0;
    // Casti zpravy rozdelene do vic ramcu.
    this._casti = [];
    this._zavrenoOhlaseno = false;

    const u = new URL(this.url);
    if (u.protocol !== 'ws:') throw new Error(`WebSocketBezKomprese umi jen ws://, ne ${u.protocol}//`);
    const dotaz = request({
      host: u.hostname,
      port: u.port || 80,
      path: u.pathname + u.search,
      headers: {
        Connection: 'Upgrade',
        Upgrade: 'websocket',
        'Sec-WebSocket-Version': '13',
        'Sec-WebSocket-Key': randomBytes(16).toString('base64'),
      },
    });
    dotaz.on('upgrade', (odpoved, zasuvka, zacatek) => {
      this._zasuvka = zasuvka;
      zasuvka.setNoDelay(true);
      this.readyState = 1;
      zasuvka.on('data', (kus) => this._prijmi(kus));
      zasuvka.on('error', (e) => this._ohlas('error', { type: 'error', message: e.message, error: e }));
      // Konec spojeni bez zaviraciho ramce: druha strana spadla nebo byla ukoncena.
      zasuvka.on('close', () => this._ohlasZavreni(1006, '', false));
      this._ohlas('open', { type: 'open' });
      if (zacatek && zacatek.length) this._prijmi(zacatek);
    });
    dotaz.on('response', (odpoved) => {
      odpoved.resume();
      this._ohlas('error', { type: 'error', message: `server neprepnul na WebSocket (odpoved ${odpoved.statusCode})` });
      this._ohlasZavreni(1006, '', false);
    });
    dotaz.on('error', (e) => {
      this._ohlas('error', { type: 'error', message: e.message, error: e });
      this._ohlasZavreni(1006, '', false);
    });
    dotaz.end();
  }

  addEventListener(druh, f) {
    if (this._posluchaci[druh]) this._posluchaci[druh].push(f);
  }

  removeEventListener(druh, f) {
    if (this._posluchaci[druh]) this._posluchaci[druh] = this._posluchaci[druh].filter((x) => x !== f);
  }

  send(data) {
    if (this.readyState !== 1) return;
    this._posli(TEXT, Buffer.from(String(data), 'utf8'));
  }

  close(kod = 1000) {
    if (this.readyState >= 2) return;
    this.readyState = 2;
    const obsah = Buffer.alloc(2);
    obsah.writeUInt16BE(kod, 0);
    try { this._posli(ZAVRENI, obsah); } catch {}
    try { this._zasuvka.end(); } catch {}
  }

  _ohlas(druh, udalost) {
    const hlavni = this['on' + druh];
    if (typeof hlavni === 'function') hlavni.call(this, udalost);
    for (const f of this._posluchaci[druh]) f.call(this, udalost);
  }

  _ohlasZavreni(code, reason, wasClean) {
    if (this._zavrenoOhlaseno) return;
    this._zavrenoOhlaseno = true;
    this.readyState = 3;
    this._ohlas('close', { type: 'close', code, reason, wasClean });
  }

  // Sklada ramce z prijatych kusu. Velka zprava prijde v mnoha kusech: spoji se az ve chvili, kdy
  // je ramec cely, at se pri kazdem kusu nekopiruje vsechno dosud prijate.
  _prijmi(kus) {
    this._kusy.push(kus);
    this._mam += kus.length;
    for (;;) {
      if (this._ramecDelka === 0) {
        if (this._mam < 2) return;
        if (this._kusy.length > 1 && this._kusy[0].length < 10) this._kusy = [Buffer.concat(this._kusy, this._mam)];
        const h = this._kusy[0];
        const delka7 = h[1] & 0x7f;
        const hlavickaDelka = delka7 === 126 ? 4 : delka7 === 127 ? 10 : 2;
        if (this._mam < hlavickaDelka) return;
        // Ramce od serveru nejsou maskovane, obsah zacina hned za delkou.
        const obsahDelka = delka7 === 126 ? h.readUInt16BE(2) : delka7 === 127 ? Number(h.readBigUInt64BE(2)) : delka7;
        this._hlavickaDelka = hlavickaDelka;
        this._ramecDelka = hlavickaDelka + obsahDelka;
      }
      if (this._mam < this._ramecDelka) return;
      const vse = this._kusy.length === 1 ? this._kusy[0] : Buffer.concat(this._kusy, this._mam);
      const ramec = vse.subarray(0, this._ramecDelka);
      const zbytek = vse.subarray(this._ramecDelka);
      this._kusy = zbytek.length ? [zbytek] : [];
      this._mam = zbytek.length;
      const hlavickaDelka = this._hlavickaDelka;
      this._ramecDelka = 0;
      this._zpracuj((ramec[0] & 0x80) !== 0, ramec[0] & 0x0f, ramec.subarray(hlavickaDelka));
    }
  }

  _zpracuj(posledni, druh, obsah) {
    if (druh === ZAVRENI) {
      const code = obsah.length >= 2 ? obsah.readUInt16BE(0) : 1005;
      const reason = obsah.length > 2 ? obsah.subarray(2).toString('utf8') : '';
      if (this.readyState === 1) {
        try { this._posli(ZAVRENI, obsah.subarray(0, 2)); } catch {}
        try { this._zasuvka.end(); } catch {}
      }
      this._ohlasZavreni(code, reason, true);
      return;
    }
    if (druh === PING) {
      this._posli(PONG, obsah);
      return;
    }
    if (druh === PONG) return;
    // Textovy nebo binarni ramec a jeho pokracovani (druh 0). Protokol DevTools posila jen text.
    this._casti.push(obsah);
    if (!posledni) return;
    const cele = this._casti.length === 1 ? this._casti[0] : Buffer.concat(this._casti);
    this._casti = [];
    this._ohlas('message', { type: 'message', data: cele.toString('utf8') });
  }

  // Ramce od klienta musi byt maskovane (RFC 6455).
  _posli(druh, obsah) {
    const n = obsah.length;
    const hlavicka = Buffer.alloc(n < 126 ? 2 : n < 65536 ? 4 : 10);
    hlavicka[0] = 0x80 | druh;
    if (n < 126) {
      hlavicka[1] = 0x80 | n;
    } else if (n < 65536) {
      hlavicka[1] = 0x80 | 126;
      hlavicka.writeUInt16BE(n, 2);
    } else {
      hlavicka[1] = 0x80 | 127;
      hlavicka.writeBigUInt64BE(BigInt(n), 2);
    }
    const maska = randomBytes(4);
    const maskovano = Buffer.allocUnsafe(n);
    for (let i = 0; i < n; i++) maskovano[i] = obsah[i] ^ maska[i & 3];
    this._zasuvka.write(Buffer.concat([hlavicka, maska, maskovano]));
  }
}

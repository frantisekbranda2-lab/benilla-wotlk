# Klient Hero Defense v prohlížeči (větev `web_client`)

Cíl: stejný klient jako `benilla.exe`, přeložený do WebAssembly, aby se Hero Defense dalo hrát
v záložce prohlížeče bez instalace. Grafika přes WebGPU (Chrome a Edge na Windows).

Vzor je [wenilla](https://github.com/Arnesen/wenilla): Benilla pro WoW 1.12 převedená do prohlížeče
(licence MIT nebo Apache 2.0, stejně jako tento klient). Náš klient pro 3.3.5a je ze stejného
základu, takže její řešení přebíráme a upravujeme. Co je převzaté, je u souboru uvedeno.

**Data Blizzardu:** prohlížeč si soubory hry stahuje ze serveru po jednom. Kdo takový server
pustí do sítě, data šíří. Server pro prohlížeč proto smí běžet jen na tomto počítači (zkoušky)
nebo za přihlášením pro kamarády, nikdy veřejně.

## Jak přeložit

Jednou: cíl překladu a překladač C pro WebAssembly (Lua je v C).

```
rustup target add wasm32-unknown-unknown --toolchain 1.98.1
mkdir -p tools/wasi-sdk
curl -sL https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-27/wasi-sdk-27.0-x86_64-windows.tar.gz | tar xz --strip-components=1 -C tools/wasi-sdk
```

Jednou také nástroj, který z přeloženého `.wasm` udělá modul pro stránku. Verze musí být stejná
jako knihovna `wasm-bindgen` v `Cargo.lock` (0.2.122):

```
cargo install wasm-bindgen-cli --version 0.2.122 --root tools/wasm-bindgen-cli
```

`tools/` a `web/dist/` jsou v `.gitignore`. Sestavení stránky (z Git Bash):

```
web/build.sh            # vývojové sestavení do web/dist (první desítky minut, další asi 4 minuty)
web/build.sh release    # hráčské sestavení (profil release)
```

Skript přeloží `benilla-web` pro `wasm32-unknown-unknown` s grafikou přes WebGPU, pustí
`wasm-bindgen` a do `web/dist` dá `index.html`, `benilla_web.js`, `benilla_web_bg.wasm` a
`wasi_stubs.js`. Vývojové sestavení má 190 MB (s ladicími údaji), prohlížeč ho z tohoto počítače
načte do dvou sekund.

Jen kontrola překladu, bez sestavení stránky:

```
WASI_SDK="$(pwd -W)/tools/wasi-sdk" cargo check --target wasm32-unknown-unknown -p benilla-app --no-default-features
```

## Jak spustit

Stránku i data vydává `benilla-web-host` (`cargo build -p benilla-web-host`). Poslouchá jen na
tomto počítači; jinou adresu než `127.0.0.1` odmítne, dokud nemá přihlášení (fáze 3).

```
M=E:/Git_projects/HeroDefenseWotlk/azerothcore/modules/mod-hero-defense
target/debug/benilla-web-host.exe --www web/dist --data "E:/Git_projects/World.of.Warcraft.3.3.5a/Data" --hd-assets "$M/assets" --hd-glue "$M/glue" --addons "$M/addon"
```

Potom v Chromu nebo Edge otevřít `http://127.0.0.1:8090/`. Do deseti sekund je vidět přihlašovací
obrazovka Hero Defense. Přihlásit se zatím nejde, síť přijde ve fázi 2.

V pracovní složce Hero Defense obojí udělá `Spustit web.bat` (zdroj v modulu serveru,
`tools\prostredi`): pustí server stránky ve vlastním okně a otevře stránku v Chromu.

## Jak zkoušet bez okna

`web/zkouska.mjs` pustí skrytý Chrome, otevře stránku, zapíše konzoli, výjimky a chyby sítě do
logu a uloží snímek. Potřebuje jen Node 24 a nainstalovaný Chrome.

```
node web/zkouska.mjs --url http://127.0.0.1:8090/ --sekund 30 --snimek ../snimky/web_login.png --log ../web_run.log
```

Další přepínače: `--snimky 10,20` (snímky i v průběhu), `--klik 640,381@10` (kliknutí v 10. sekundě),
`--text "hdtest@12"` (napsání textu), `--klavesa Enter@14`, `--sirka` a `--vyska` okna.

## Jak to funguje

- **Vstup.** `crates/benilla-web` je tenká knihovna pro stránku: nastaví výpis pádů do konzole
  a zavolá `benilla_app::run`, stejně jako `benilla.exe`. Stránka je `web/index.html`.
- **Data hry.** V prohlížeči není disk. `Chain` (`benilla-formats/src/chain_web.rs`) proto místo
  archivů MPQ čte ze serveru stránky: `GET /data/<jméno souboru>`, `HEAD` pro dotaz na existenci,
  `/data/__index` pro seznam jmen a `/data/__locale` pro jazyk instalace. Čte se synchronně
  (`XMLHttpRequest`), protože klient čte data uprostřed snímku na desítkách míst.
- **Soubory Hero Defense** mimo archivy (modely, menu, addon) vydává server pod `/hd/assets`,
  `/hd/glue` a `/hd/Interface/AddOns`. Klient je čte přes `benilla_formats::web::read_loose`;
  jména porovnává server bez ohledu na velikost písmen.
- **Nastavení spuštění.** Místo proměnných prostředí čte klient `window.__benilla_env` ze stránky
  a parametry adresy (`crate::webenv`): `WOW_HOST` je klíč `host`, `HD_ASSETS` je `hd_assets`.
- **Uložený stav** (`Config.wtf` a další malé soubory) je v `localStorage` prohlížeče pod klíči
  `benilla:<cesta>` (`local_state::web_store`). Záznamy do `Logs\` v prohlížeči nevznikají.
- **Čas.** `std::time::Instant` v prohlížeči spadne, všude je `web_time::Instant` (na Windows je
  to tentýž typ).
- **Co v prohlížeči zatím neběží:** síť (klient běží bez spojení), zvuk (běží potichu), schránka,
  zápis souborů na disk. Okno je vždy v režimu okna, velikost určuje stránka.

## Průzkum (4. 12. 2026)

- Bevy 0.18.1 a wgpu 27 jsou stejné jako ve wenille. Ze 46 souborů, které wenilla kvůli
  prohlížeči upravila, jich 36 existuje i tady na stejném místě.
- Na `wasm32` se vynechá schránka (`arboard`), alokátor `mimalloc` a zvukové zařízení přes `cpal`
  bez Web Audio. `getrandom` bere náhodu z prohlížeče (`js`), SRP6 přihlášení ji potřebuje.
- Lua 5.1 zůstává v C: `third_party/lua-src` ji pro `wasm32-unknown-unknown` přeloží překladačem
  z wasi-sdk (`$WASI_SDK`) s LLVM SJLJ místo `longjmp`. `third_party/mlua-sys` je kopie
  z wenilly: `lua_Integer` zůstává 64bitový i na `wasm32` (`third_party/mlua-sys/BENILLA.md`).
  Benilla pro 1.12 mezitím Lua přepsala do Rustu (`benilla-lua`); tady zatím ne.
- Po těchto úpravách se při průzkumu přeložily všechny knihovny a v `benilla-app` zbývalo 16 chyb:
  zvuk streamovaný ze souboru (kira ho na `wasm32` nemá), schránka, místní čas a míchání
  `std::time::Instant` s `bevy::platform::time::Instant`. Vyřešeno ve fázi 1.
- Hlavní práce je za běhu, ne v překladu: v prohlížeči nejsou vlákna, přímé TCP, soubory ani
  `std::time::Instant` (spadne). Míst, která je používají, je tu podobně jako ve wenille.

## Fáze

| Fáze | Co | Stav |
|---|---|---|
| 1 | Přihlašovací obrazovka v prohlížeči: překlad do wasm, data přes HTTP, hodiny, plátno, server pro zkoušky | hotovo 4. 12. 2026 |
| 2 | Hra ve světě: síť přes WebSocket, modely, addon Hero Defense, zvuk, ukládání nastavení | |
| 3 | Server pro kamarády s přihlášením | |
| 4 | Výkon při vlnách a načítání přes internet | |

### Fáze 1 (4. 12. 2026)

Ověřeno skrytým Chromem (WebGPU na grafické kartě NVIDIA) proti `benilla-web-host` na tomto
počítači: přihlašovací obrazovka Hero Defense se vykreslí stejně jako v `benilla.exe` (pozadí,
logo, pole, menu vpravo dole), jde do ní psát a klikat (Nastavení otevře okno voleb). Od otevření
stránky to trvá asi 6 sekund, z toho katalogy DBC 3 sekundy. Kromě samotného klienta se stáhne
asi 38 MB dat; server je označuje jako neměnná, takže je prohlížeč příště vezme ze své mezipaměti.
Běžný klient pro Windows s úpravami dál prochází kontrolou překladu (`cargo check -p benilla`);
sestavený a spuštěný z této větve zatím nebyl.

Co zůstalo na další fáze:

- Síť: `net/io.rs` v prohlížeči nespouští vlákna a klient běží bez spojení. `benilla-web-host` už
  má most WebSocket na TCP (`/ws/3724`, `/ws/8085`), klient ho zatím nepoužívá.
- Zvuk: `Mixer::new` v prohlížeči hned skončí chybou a klient běží potichu.
- Addon ve hře: seznam addonů (`ui_script/addons.rs`, `manifest_in`) prochází složku přes
  `std::fs`, v prohlížeči proto žádný addon nenajde. Obrázky a písma z addonu už přes HTTP jdou.
- Ukládání nastavení: zápis do `localStorage` je hotový, ale `Config.wtf` klient ukládá při vstupu
  do světa a při ukončení, a stránka se neukončuje, jen zavře. Chybí uložení při skrytí stránky.
- Volné soubory instalace (`eula.html`, `tos.html` a další v `Data\enUS`) server nevydává; menu
  Hero Defense je nepotřebuje.
- Načítání přes internet: každý soubor je jeden dotaz a klient při něm stojí. Na tomto počítači
  to nevadí, pro kamarády bude potřeba dotazy slučovat nebo předem stáhnout to, co menu potřebuje.
  Server také u seznamu jmen hlásí `complete: false`, takže se klient na každý chybějící soubor
  ptá zvlášť.

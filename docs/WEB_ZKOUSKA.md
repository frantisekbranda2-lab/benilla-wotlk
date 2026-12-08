# Regresní zkouška klienta v prohlížeči

Zkouška odehraje ve skrytém Chrome jednu celou hru Hero Defense tak, jak ji hraje hráč: přihlásí
se, vejde do lobby, spustí hru, zvolí rasu, postaví jednotku, nechá projít devět vln, při boji se
otáčí a chodí, přesune se do arény a zpět a hru ukončí. Potom z logu vyhodnotí 16 bodů a řekne
PROŠLA, nebo NEPROŠLA. Trvá 4,5 minuty (proti hostingu 5,5), okno prohlížeče při ní není vidět
a nepotřebuje člověka. S přepínačem `--boj` hrdina po celou dobu vln běhá uprostřed boje
a rozhlíží se myší (část Boj s pohybem).

Pouští se po každé změně klienta, stránky, menu, addonu nebo herního modulu, než se změna dostane
k hráčům, a znovu po nasazení na hosting.

Všechno je v repozitáři klienta (větev `web_client`): spouštěč a vyhodnocení
[web/zkousky/hra.mjs](../web/zkousky/hra.mjs), nástroj, který ovládá prohlížeč,
[web/zkouska.mjs](../web/zkouska.mjs) (jeho přepínače popisuje [WEB_KLIENT.md](WEB_KLIENT.md),
část Jak zkoušet bez okna) a jeho spojení s prohlížečem [web/zkouska_ws.mjs](../web/zkouska_ws.mjs).
Příkazy níže se pouštějí ze složky `benilla-wotlk-web`.

## Rychle

Na vlastním počítači, když běží herní server a server stránky (viz Co je potřeba):

```
node web/zkousky/hra.mjs
```

Výpis prošlé zkoušky (8. 12. 2026, hráčské sestavení, karta NVIDIA):

```
Regresni zkouska klienta v prohlizeci: hra (hrdina Hdvalecnik)
  OK    zkouska dobehla               262 s
  OK    stranka bez padu a vyjimek
  OK    WebGPU                        adapter: nvidia lovelace
  OK    prihlaseni a vstup do sveta   Hdvalecnik v 6.4 s
  OK    predehrati shaderu            3320 variant
  OK    lobby a start hry             arena 4 v 47.4 s
  OK    volba rasy                    Human v 52.9 s
  OK    vlny 1 az 9                   Vlna 9 (Ogrove (brneni)): 48 s, zabito 8, proslo 10, padlych jednotek 1 / 1, HP nepratele 989
  OK    zasoba souboru                4681 cteni ze zasoby, mimo 0, stazeno 0 MB, pozadi hotovo
  OK    preklad shaderu mimo snimek   spusteno 2193, hotovo 2193, selhalo 0
  OK    ukazatel snimku a odezvy      "160 fps · 17 ms", odezva 17 ms
  OK    zaseky                        0 snimku nad 50 ms za 160 s (smi byt 3), prumer 131 snimku za sekundu
  OK    propady snimku                1 z 309 pulsekund pod 78 snimku za sekundu (smi byt 6), median 131, nejnizsi 76 v 143.4 s
  OK    teren za hry                  0 dlazdic nacteno znovu po uvolneni, 0 staveb kolize terenu v merenem useku
  OK    zvuk pri nacitani             0 ms ticha v 0 vypadcich (smi byt 100 ms)
  OK    chyby klienta a site
VYSLEDEK: PROSLA (16 bodu)
```

Příkaz končí kódem 0 (prošla), 1 (neprošla) nebo 2 (zkouška se vůbec nepustila; důvod napíše).
Log, snímky a tento výpis (`hra.vysledek.txt`) ukládá do `%TEMP%\hd-web-zkouska`; cesty vypíše
na konci.

## Co je potřeba

Na počítači, ze kterého se zkouší:

- **Windows s grafickou kartou a Chrome.** Klient kreslí přes WebGPU, i ve skrytém okně na
  skutečné kartě. Edge jde přepínačem `--chrome <cesta k msedge.exe>` (nezkoušeno).
- **Node.js 22 nebo novější** (psáno a zkoušeno s 24). Nic dalšího se neinstaluje, žádné `npm`.
- **Repozitář klienta ve větvi `web_client`.** Git Bash zkouška nepotřebuje, jde z PowerShellu
  i z příkazového řádku.

Pro zkoušku na vlastním počítači navíc:

- **Pracovní složka s vlastním serverem** podle `docs/NAVOD_PRO_ADAMA.md` v modulu serveru
  (část B) a v ní běžící databáze, přihlašovací a herní server (`Spustit server.bat`).
- **Sestavená stránka a server stránky** podle [WEB_KLIENT.md](WEB_KLIENT.md) (Jak přeložit, Jak
  spustit). `Spustit web.bat` s proměnnou `HDW_BEZ_PROHLIZECE=1` pustí server stránky na
  `http://127.0.0.1:8090/` a prohlížeč neotevře; vydává vývojové sestavení (`web\dist`). Čísla
  o zásecích a snímcích v tomto dokumentu jsou z hráčského sestavení (`web/build.sh play
  web/dist-hraci`), které jde vydat takto (z Git Bash, `M` je složka modulu serveru):

  ```
  target/debug/benilla-web-host.exe --state <složka mimo repozitář> --www web/dist-hraci --data "<WOW_INSTALL>/Data" --hd-assets "$M/assets" --hd-glue "$M/glue" --addons "$M/addon"
  ```

- **Účet `hdtest`** (heslo `hdtest`, práva správce hry 3) **s hrdinou `Hdvalecnik`**, stejný jako
  pro ostatní zkoušky (`tools/vyvoj/CTI_ME.md` v modulu). Práva jsou nutná: zkouška hru zrychluje
  příkazy `DEV;…`, které herní server bere jen od správce hry. Kdo hrdinu nemá, pustí zkoušku
  s `--hrdina Zkousec --novy-hrdina`; ta si ho založí v menu (a ověří tím i menu). Smazat ho pak
  jde v okně herního serveru: `character erase Zkousec`.
- **Nikdo jiný ve hře.** Hra je na serveru jedna společná: zkouška ji spustí všem, kdo jsou
  v lobby, a na konci ji ukončí.

Pro zkoušku proti hostingu je to popsané zvlášť (Zkouška proti hostingu).

## Kroky zkoušky

Časy jsou sekundy od otevření stránky. `S` je začátek hry: 40 při přihlášení adresou
s hotovým hrdinou, 90 při přihlášení formulářem nebo se zakládáním hrdiny (jiný čas: `--start`).
Okno má vždy 1917×915 bodů, protože na téhle velikosti závisí souřadnice kliknutí v menu.

Časy jsou jmenovité. Zkouška na dvou místech čeká na klienta: před klikáním v menu na řádek
`net: parked at character select` (menu je připravené) a 30 s před začátkem hry na řádek
`net: in world as` (hrdina je ve světě). Když klient na pomalejším připojení nebo při prvním
stahování nestihne jmenovitý čas, zkouška počká (nejdéle 180 s) a všechny další kroky o tu dobu
posune; do logu to zapíše řádkem `[zkouska] cekani na "…": dockal se po 12.3 s, dalsi kroky jsou
posunute o 12.3 s`. Jména snímků zůstávají podle jmenovitých časů.

| Čas | Krok | Co se tím ověřuje |
|---|---|---|
| 0 | Skrytý Chrome otevře stránku. Na vlastním počítači jsou účet a hrdina v adrese (`?user=…&pass=…&char=…`), na serveru s přihlášením se ve 4. až 8. sekundě vyplní formulář (jméno účtu, heslo ze souboru, Enter). | stránka se načte, prohlížeč má WebGPU, přihlášení herním účtem |
| do S | Klient stáhne zásobu souborů (nový profil prohlížeče 134 MB před startem, dál na pozadí), předehřeje shadery a vejde s hrdinou do světa k hradu. | stahování a zásoba, předehřátí, vstup do světa |
| 16–52 | Jen s `--novy-hrdina`: počká na menu, snímek (24), kliknutí Hrdinové (26), Nový hrdina (30), pole jména (36), napsání jména, Vytvořit hrdinu (41), snímek (46) a kliknutí Hrát (52). | menu, založení hrdiny, vstup do hry tlačítkem |
| S−30 | Počká, až je hrdina ve světě. | |
| S−4 | Přečte stav stránky (zásoba, shadery, odezva). | zásoba je stažená dřív, než hra začne |
| S−2 | Snímek. | lobby před připojením |
| S | Do chatu `/run HeroDefenseLobbyMain:Click()`: tlačítko Připojit se. | lobby |
| S+5 | Totéž znovu: tlačítko Start hry. | start hry, přesun do arény |
| S+10 | `P;0`: první karta nabídky ras (Human). | volba rasy, lišta jednotek |
| S+15 | `P;0`: první karta nabídky kouzel hrdiny. | nabídka karet kouzel, naučení kouzla |
| S+20 | `DEV;gold` a `DEV;build;0`: zlato a jednotka první linie postavená před hrdinou. | stavba jednotky |
| S+26 | Časovač v klientovi: každých 12 s `DEV;jump;N` pro N = 1 až 9 (v časech S+38 až S+134), hra tím přeskakuje na další vlnu a nečeká na dobití té předchozí. | začátky vln, devět druhů nepřátel, boj jednotky |
| S+30 | Snímek. | hra běží, fáze stavby |
| S+44 až S+204 | Měření záseků a propadů (`--zaseky`): každý snímek delší než 50 ms a snímky za sekundu po půlsekundách. | plynulost při vlnách, otáčení a přesunech |
| S+60, S+72, S+84, S+96 | Podržení kláves A (1,2 s), D (1,2 s), W (2 s), A (2 s). | otáčení a chůze za boje |
| S+80, S+130 | Snímky. | běžící vlny (kolem 3. a 8.) |
| S+156, S+168 | `DEV;tp;arena` a otočení klávesou D. | přesun do arény |
| S+175 | Snímek. | pohled v aréně, vlna 9 zblízka |
| S+176, S+188 | `DEV;tp;castle` a otočení klávesou A. | přesun zpět k hradu |
| S+206 | `DEV;end`: konec hry bez zápisu do žebříčku. | hra na serveru nezůstane rozehraná |
| S+211 | Přečte stav stránky znovu. | zásoba, shadery, odezva a ukazatel po hře |
| S+222 | Zeptá se prohlížeče na grafickou kartu, udělá poslední snímek a skončí. | |

Příkazy `DEV;…` a `P;0` jsou zprávy addonu serveru (`SendAddonMessage("HD", …)`), psané do chatu
přes `/run`. Zkouška tedy prochází stejnou cestou jako hráč s addonem: chat, Lua v klientovi,
zpráva serveru, odpověď serveru.

## Vyhodnocení

Zkouška prošla, když projde všech 16 bodů. Každý bod se čte z logu (`<jméno>.log`); sloupec Kde
hledat říká, co v logu nebo jinde ukáže příčinu.

| Bod | Projde, když | Kde hledat, když neprojde |
|---|---|---|
| zkouska dobehla | log končí řádky `[zkouska] sit: …` | spadl prohlížeč nebo zkouška; poslední řádky logu. Řádek `[zkouska] ladici spojeni s Chrome se zavrelo (kod …)` znamená, že nástroj přišel o spojení s prohlížečem a skončil sám; hra, která v tu chvíli běžela, zůstala na serveru rozehraná (konec části Když se změní hra) |
| stranka bez padu a vyjimek | v logu není `[PAD]`, `[VYJIMKA]`, `panicked at` ani `RuntimeError: unreachable` | řádek s chybou a pár řádků před ním |
| WebGPU | prohlížeč našel grafickou kartu (`[zkouska] WebGPU adapter: …`) | Chrome bez karty: vzdálená plocha, virtuální počítač, starý ovladač |
| prihlaseni a vstup do sveta | v logu je řádek `net: in world as <hrdina>` | špatný účet, heslo nebo jméno hrdiny; neběží herní server; stahování delší než 180 s (`-- --cekej-nejdyl 600`); kliknutí v menu mimo tlačítka (snímky 24 a 46, řádek `login: QuitGame` znamená trefené tlačítko Konec) |
| predehrati shaderu | řádek `pipeline warm: menagerie up` | klient se zastavil při načítání; snímek S−2 |
| lobby a start hry | po sekundě S přišlo od serveru `Hra zacina! Tvoje arena: N` | účet nemá práva; hra už běží (jiný hráč, nedokončená zkouška); chyba addonu; snímek S+30 |
| volba rasy | od serveru přišlo `Stavis za rasu …` | totéž, navíc chyba v okně volby rasy |
| vlny 1 az 9 | od serveru přišel souhrn vlny 9 (`Vlna 9 (…): … zabito …`) | herní server spadl nebo se vlny nespustily; `logs/Server.log` a `logs/HeroDefense.log` serveru |
| zasoba souboru | po hře `mimo` 0 a žádná chyba zásoby | v seznamu zásoby chybí soubor, který hra čte (vypíše jména); doplnit `web/zasoba.txt` podle `tools/klient/CTI_ME.md` v modulu. POZOR místo CHYBA znamená, že se zásoba při hře ještě stahovala: pustit zkoušku znovu se stejným profilem |
| preklad shaderu mimo snimek | `selhalo` 0 a skoro vše spuštěné je hotové | změna v `third_party/bevy_render` nebo v háčku stránky (`window.__benilla_pipeline`) |
| ukazatel snimku a odezvy | ukazatel v rohu má tvar `154 fps · 3 ms` a odezva je číslo | `ukazatelSnimku()` ve `web/index.html`, `publish_latency` v `ui_net.rs` |
| zaseky | nejvýš 3 snímky nad 50 ms za 160 s hry (jiný limit: `--zaseku N`) | pod řádkem `zaseky …` v logu je u každého záseku čas, délka a funkce klienta; čtení výpisu popisuje WEB_KLIENT.md, Na co si dát pozor |
| propady snimku | nejvýš 6 půlsekund z měřeného úseku má méně než 60 % mediánu snímků za sekundu (jiný limit: `--propadu N`). Půlsekunda je to, co průměruje ukazatel v rohu stránky; snímky při propadu můžou být krátké (pod 50 ms), takže je bod zaseky nevidí | řádek `pulsekundy …` říká medián, nejnižší půlsekundu a kdy byla; pod ním je, kolik milisekund na snímek stály funkce klienta v propadech proti celému měření. Čtení popisuje část Boj s pohybem |
| teren za hry | klient za hry nenačetl znovu žádnou dlaždici terénu, kterou předtím uvolnil (řádek `terrain: tile (x, y) reloads after its release` v logu není) | hrdina přeběhl dál, než kolik terénu si klient drží v záloze (`KEEP_BAND_CHUNKS` v `terrain_stream/window.rs`); každé znovunačtení staví v prohlížeči kolizi dlaždice 25 až 40 ms uvnitř snímku (`browser collider build exceeded 8 ms`), řada dlaždic najednou. Počet staveb kolize v měřeném úseku je ve výpisu pro srovnání |
| zvuk pri nacitani | při načítací obrazovce vstupu do světa zaznělo nejvýš 100 ms ticha (jiný limit: `--ticho ms`). Klient to píše sám řádkem `audio: held mix released: … N underrun(s), M ms of silence while held`. Když hudba menu nehrála, bod se nepočítá (`-`) | `sound/output/web.rs` (`hold_ahead`, `release_ahead`) a `sound/glue.rs`; WEB_KLIENT.md, část Zvuk při načítání |
| chyby klienta a site | žádný řádek `ERROR` klienta, chyba konzole ani chyba sítě kromě známých (`favicon.ico`, `could not set cursor position`) | vypíše první takový řádek; známé řádky jsou v `ZNAME_CHYBY` v `hra.mjs` |

K zásekům: na počítači, kde zkouška vznikla, má hra s opravami z changelogu 36 nula záseků
a bez nich sedm až osm (nejdelší 167 až 178 ms), limit 3 je mezi tím. Bod je citlivý na to, co
dalšího na počítači běží: když na něm současně běžela hra, klesl průměr ze 119 na 74 až 89
snímků za sekundu a zkouška napočítala dva až šest snímků dlouhých 50 až 61 ms (jednou tedy
neprošla). Proto:

- zkoušku pouštět na počítači, který zrovna nedělá nic náročného na grafickou kartu,
- když bod neprojde, přečíst výpis pod řádkem `zaseky …` v logu. Zásek klienta má jednu
  dlouhou příčinu (stovka milisekund v jedné funkci, nebo malá práce a čekání na prohlížeč);
  zatížený počítač dává snímky těsně nad 50 ms s prací rozloženou do mnoha funkcí. V druhém
  případě zkoušku zopakovat,
- na pomalejším počítači si limit ověřit prvním během a případně zvednout (`--zaseku N`).

Snímky stránky, které se protáhly ve chvíli, kdy zkouška pořizovala snímek obrazovky, se
nepočítají (řádek `pri snimku obrazovky v 220.1 s: 317 ms (nepocita se)`): focení zaměstná
prohlížeč a klient na něj při čtení souboru čeká. Hráč tohle nezažije.

Log jde vyhodnotit znovu bez hraní: `node web/zkousky/hra.mjs --vyhodnot <log> --hrdina
<jméno hrdiny>`.

Když klient za hry přijde o spojení (v logu `net: world stream closed: websocket closed`;
neprojdou pak vlny, ukazatel ani chyby klienta), řekne řádek `zkouska: websocket /ws/8085 zavren:
kod …`, jak spojení skončilo. Zapisuje ho zkouška sama, klient kód nepíše:

- `kod 1006, neciste, spojeni spadlo`: spojení spadlo po cestě mezi prohlížečem a serverem,
- `ciste, zavrel ho server` (kód 1005 nebo 1000): ukončil ho herní server nebo server stránky.
  Důvod je potřeba hledat na serveru (`tools/prostredi/linux/CTI_ME.md` v modulu, Když hráče za
  hry odpojí),
- `zavrela ho stranka` u `/ws/3724` a u prvního `/ws/8085` je v každém běhu: klient tak přechází
  z přihlášení do světa.

Po takovém běhu zůstane na serveru rozehraná hra (konec části Když se změní hra).

Druhá polovina pravdy je na serveru. Ve výpisu hry (`server\logs\HeroDefense.log`, na hostingu
`hd log hd 12`) má po zkoušce být:

```
[S] server: Hdvalecnik se pripojil do lobby (hracu 1)
[S] server: Start hry, hracu 1: Hdvalecnik (arena 4)
[S] server: Vlna 1: Zajici
…
[S] server: Vlna 9 hotova: 48 s, hracu 1, nepratel nejvic 10, tick mapy prumer 10 ms, max 24 ms
[S] server: Konec hry: ukonceno vyvojarem, vln 9, trvala 3 min
```

a v `Errors.log` vedle něj nemají přibýt řádky. Řádek `Konec hry` říká, že na serveru nezůstala
rozehraná hra; `tick mapy` je zátěž herního serveru při vlně.

## Boj s pohybem

Základní zkouška drží klávesu čtyřikrát na vteřinu dvě a pohled myší nemění. Propady snímků při
běhání a rozhlížení za boje (backlog 33 v modulu serveru) v ní vidět nejsou, proto má zkouška
druhý scénář:

```
node web/zkousky/hra.mjs --boj --jmeno boj
```

Liší se takto (časy od začátku hry `S`; všechno po stavbě je o 24 s později než v základní
zkoušce a běh trvá 286 s):

| Čas | Krok |
|---|---|
| S+20 | `DEV;gold` a časovač v klientovi, který každých 0,35 s zkusí postavit další linii (`DEV;build;0` až `5`); hrdina se při tom na místě otočí dokola (klávesa A, 2,3 s). Server staví na pole, kde hrdina stojí, takže se postaví jen první jednotka a dalších pět pokusů skončí hláškou „pole už je obsazené“. Šest jednotek staví `--daleko`. |
| S+34 | `.cheat god on` (nesmrtelnost správce hry). Před hrou hrdinu neochrání úplně: kolem 8. vlny obvykle padne (`Padl jsi!`) a do konce kola leží. |
| S+38 | časovač vln, `DEV;jump;1` až `9` po 12 s (do S+146). |
| S+60 až S+172 | `--pohyb`: hrdina běhá tam a zpět, na koncích se otáčí klávesami a při běhu se rozhlíží tažením myši, pomalu i prudce. |
| S+68 až S+228 | měření záseků a propadů. |
| S+180, S+200 | přesun do arény a zpět k hradu. |
| S+230 | `DEV;end`. |

`--boj --daleko` staví jinak: časovač po 0,7 s a hrdina při stavbě běží 4,4 s rovně (asi
90 yd), takže postaví šest jednotek v řadě. Boj pak vede daleko od hradu a při běhání přechází
hranici, na které klient mění řadu dlaždic terénu; hlídá to bod „teren za hry“.

Jak číst výsledek:

- `pulsekundy 108-268 s: median 142 snimku za sekundu, nejnizsi 83 v 169.3 s, pod 85 (60 %
  medianu) 2 z 310 pulsekund`: medián je běžný stav, nejnižší půlsekunda je to, co hráč vidí
  na ukazateli v rohu jako propad.
- Pod řádkem `propady: hlavni vlakno pracovalo …` jsou funkce klienta se třemi čísly: milisekundy
  na snímek v propadech, za celé měření a rozdíl; řazeno podle rozdílu. Nahoře je tedy to, co
  v propadech přibylo. Skrytý Chrome kreslí bez omezení, hlavní vlákno je proto vytížené pořád
  a podíly času nic neřeknou; čas na snímek ano.
- S `--dotaz "ui_mesh_stat=1"` píše klient každých 5 s, kolik sítí rozhraní přepsal: `ui mesh:
  596 frames in 5.0 s, 596 rebuilds — per rebuild 2962 quads in 1592.0 runs, 4.4 meshes
  rewritten (most 853)`. Za boje se rozhraní skládá každý snímek (ukazatele života se hýbou);
  přepsaných sítí má být pár, ne všechny.

Co bylo naměřeno 8. 12. 2026 (místní hra, karta nevytížená ničím jiným; staré sestavení je to
z changelogu 36 s opravou zvuku):

| Scénář a sestavení | Medián | Nejnižší půlsekunda | Propady | Práce na snímek |
|---|---|---|---|---|
| `--boj`, staré | 121 | 63 | 10 z 309 (neprošlo) | 8,1 ms, v propadech 14,6 ms |
| `--boj`, s úpravou rozhraní | 142 | 83 | 2 z 310 | 6,9 ms, v propadech 11,9 ms |
| `--boj --daleko`, staré | 109 | 48 | 13 z 309 (neprošlo), 7 staveb kolize terénu | 8,8 ms, v propadech 17,6 ms |
| `--boj --daleko`, nové | 106 | 66 | 0 z 310, žádná stavba kolize | 9,0 ms |

Výchozí limit šesti propadů je mezi starým a novým sestavením. Čísla platí pro skrytý Chrome na
jednom počítači; u hráče v okně na monitoru jsou nižší (část Co zkouška nepokrývá).

## Snímky

Vyhodnocení čte jen log. Co je na obrazovce, řeknou snímky; stojí za to je po zkoušce projít
(agent je umí přečíst jako obrázky).

| Soubor | Co na něm má být |
|---|---|
| `<jméno>-24.png`, `<jméno>-46.png` (jen `--novy-hrdina`) | menu Hero Defense s tlačítky vlevo; na druhém je vpravo nový hrdina vybraný a pod ním tlačítko Hrat |
| `<jméno>-<S−2>.png` | hrdina u hradu, uprostřed nápis Lobby, vpravo dole okno lobby s tlačítkem Pripojit se |
| `<jméno>-<S+30>.png` | nahoře `HRAD (tvoje arena N)` a fáze stavby, vpravo náhled další vlny, v chatu `Hra zacina!` a `Stavis za rasu …` |
| `<jméno>-<S+80>.png`, `<jméno>-<S+130>.png` | běžící vlna: nahoře `Vlna N / 30` a počet nepřátel, v aréně nepřátelé s ukazateli života, vpravo okno Poskozeni s jednotkou Puskar |
| `<jméno>-<S+175>.png` | pohled z východu arény na vlnu 9 (ogři zblízka). Hrdina tu obvykle padne (`Mrtvy` vlevo nahoře, v chatu `Padl jsi! Ozijes na konci kola.`); to je v pořádku, nebrání se |
| `<jméno>.png` | konec: hrdina zpět u hradu a uprostřed okno Konec hry s textem `ukonceno vyvojarem` a `Odehranych vln: 9` |

Na všech má být vpravo dole ukazatel `… fps · … ms` a nikde černé nebo růžové plochy místo
modelů a textur.

## Zkouška proti hostingu

Ověřuje totéž přes internet: přihlašovací formulář stránky, stahování zásoby, odezvu. Hra na
hostingu je jedna společná a zkouška v ní spouští vývojářské příkazy, proto:

- **jen když nikdo nehraje** (`hd zkouska stav` vypíše `ve svete: 0`) a po domluvě s tím, kdo
  hosting spravuje,
- **se zkušebním účtem, který existuje jen po dobu zkoušky.** Účet má práva správce hry a herní
  porty jsou otevřené do internetu, takže se zakládá s náhodným heslem a hned po zkoušce maže,
- adresu serveru, heslo ani klíč nepsat do gitu, do logů ani do zpráv. `<server>` níže je adresa
  nebo doména hostingu; zná ji správce.

Co je potřeba navíc:

- **Přístup přes SSH** jako `root` klíčem (jak ho zařídit i pro agenta, je v
  `tools/prostredi/linux/CTI_ME.md` v modulu serveru, část Přístup dalšího člověka).
- **Povolená adresa:** když stránka není otevřená všem (`hd stav` vypíše povolené adresy místo
  „otevrena vsem adresam“), pouští jen adresy přidané přes `hd povolit <veřejná adresa počítače,
  ze kterého se zkouší>`. Bez toho zkouška skončí kódem 2 („stránka neodpovídá“). `hd povolit`
  pouští znovu server stránky a odpojí hráče v prohlížeči, takže taky jen když nikdo nehraje.

Postup (`ssh` je `C:\Windows\System32\OpenSSH\ssh.exe`, když je klíč ve správci klíčů Windows):

```
ssh root@<server> "hd zkouska stav"
ssh root@<server> "hd zkouska zaloz" > <soubor s heslem mimo repozitář>
node web/zkousky/hra.mjs --adresa https://<server>/ --ucet zkouska --heslo-soubor <soubor s heslem> --hrdina Zkousec --novy-hrdina --jmeno hosting
ssh root@<server> "hd zkouska uklid"
ssh root@<server> "hd log hd 12"
```

1. `hd zkouska stav`: `ve svete: 0` znamená, že nikdo nehraje. Jinak počkat.
2. `hd zkouska zaloz` založí účet `zkouska` s právy správce hry a na výstup dá jen jeho heslo;
   přesměrování ho uloží do souboru, aniž by se kde ukázalo. Odmítne, když někdo hraje nebo účet
   už existuje.
3. Zkouška vyplní formulář (heslo čte ze souboru, v logu je jen počet napsaných znaků), založí
   v menu hrdinu `Zkousec`, vejde do hry a odehraje ji. Nový profil prohlížeče stáhne před
   startem 134 MB; zkouška na menu i na vstup do světa počká, takže trvá o to déle.
4. `hd zkouska uklid` počká, až hrdina odejde ze světa (minutu po zavření prohlížeče), smaže
   hrdiny účtu i účet a vypíše `zkusebni ucet zkouska: 0, jeho hrdinu: 0`. Soubor s heslem pak
   smazat. Úklid pustit i tehdy, když zkouška neprošla nebo spadla.
5. `hd log hd 12` ukáže poslední řádky hry na serveru: má tam být `Vlna 9 hotova: …` a `Konec
   hry: ukonceno vyvojarem, vln 9`. `hd stav` má u všech čtyř služeb `active`.

Opakovaná zkouška se stejným účtem a hrdinou (mezi `zaloz` a `uklid`) už hrdinu nezakládá:
místo `--novy-hrdina` jen `--hrdina Zkousec`.

Po nahrání klienta z changelogu 39 (8. 12. 2026 v 18:51) prošlo všech 16 bodů: odezva 42 ms,
0 snímků nad 50 ms, medián 127 snímků za sekundu a jedna půlsekunda pod 76, 0 ms ticha při
načítání, zásoba `mimo` 0 a nic se nestahovalo znovu, na serveru `tick mapy prumer 10 ms, max
12 ms`. Starší měření:

Co zkouška na hostingu naměřila 7. 12. 2026 (z domácího připojení, dva běhy): všech 13 bodů,
0 záseků za 160 s, odezva 44 až 75 ms, zásoba `mimo` 0, na serveru `tick mapy prumer 10 ms`.
Po nasazení changelogu 36 (`hd aktualizovat`, 8. 12. 2026, tři běhy): prvnímu běhu se 22 s po
startu hry zavřelo spojení s herním serverem a příčina se nenašla (backlog 31 v modulu); dva
další prošly všemi 13 body, odezva 42 a 49 ms, 1 a 0 snímků nad 50 ms.

Když `hd` příkaz `zkouska` nezná (hosting má starší verzi než changelog 36), jde skript pustit
rovnou z gitu, z Git Bash nebo příkazového řádku ve složce modulu serveru:

```
ssh root@<server> "bash -s -- zkouska stav" < tools/prostredi/linux/hd
```

## Další možnosti

| Přepínač | K čemu |
|---|---|
| `--bez-shaderu` | před během smaže ze zkušebního profilu uložené přeložené shadery: hra jako u hráče, který hraje poprvé (záseky z překladu shaderů se jinak ukážou jen při prvním běhu) |
| `--profil <nová složka>` | úplně nový hráč: stáhne i celou zásobu |
| `--dotaz "shadery=0&cteni=0"` | vypne opravy záseků z changelogu 36, na porovnání (s `--bez-shaderu`); další vypínače jsou ve WEB_KLIENT.md |
| `--start <s>` | jiný jmenovitý začátek hry (zkouška na klienta čeká sama, obvykle není potřeba) |
| `--zaseku <n>` | jiný limit záseků |
| `--boj` | hrdina za vln běhá kolem své jednotky uprostřed boje, otáčí se a rozhlíží myší (část Boj s pohybem) |
| `--daleko` | s `--boj`: šest jednotek v řadě a boj asi 90 yd od hradu, kde hrdina při běhání přechází hranici dlaždic terénu |
| `--propadu <n>` | kolik půlsekund smí spadnout pod 60 % mediánu snímků za sekundu (výchozí 6) |
| `--ticho <ms>` | kolik ticha smí zaznít při načítací obrazovce (výchozí 100) |
| `--jmeno`, `--vystup` | jméno běhu a složka výstupů, aby se běhy nepřepisovaly |
| `-- <přepínače>` | cokoli za dvěma pomlčkami jde do `web/zkouska.mjs`, třeba `-- --rychlost 20 --odezva 30` (pomalejší síť) |

## Co zkouška nepokrývá

- Víc hráčů najednou, bosse (vlny 10, 20, 30), výhru a zápis do žebříčku, předměty, obchodníky,
  knihy kouzel a talenty. Kouzla hrdinů a addon mají vlastní zkoušky v modulu serveru
  (`tools/vyvoj/CTI_ME.md`: `zkouska_kouzel.js`, `addon_bez_okna.js`).
- Zvuk kromě načítací obrazovky (jestli hraje, řekne `--js
  "JSON.stringify(window.__benilla_audio)@60"`), klienta pro Windows, Edge a jiné grafické karty.
- Okno na monitoru: skrytý Chrome kreslí bez omezení obnovovací frekvencí a bez jiné zátěže
  karty, takže dává víc snímků než hra u hráče. Propady hledá poměrem k mediánu, ne pevným číslem.
- Výkon při velké zátěži: `DEV;stress` s `--fps` a `--cpu` podle WEB_KLIENT.md.
- Server stránky sám (přihlášení, zamykání účtu, sezení, certifikát, povolené adresy):
  `cargo test -p benilla-web-host`. Jména souborů zásoby: `cargo test -p benilla-formats --test
  web_names`. Překlad pro Windows a pro prohlížeč: `cargo check -p benilla-app` a příkaz
  `cargo check --target wasm32-unknown-unknown …` z WEB_KLIENT.md. Tyhle rychlé zkoušky patří
  před regresní zkoušku.

## Když se změní hra

Zkouška se opírá o pár věcí, které se s hrou můžou změnit. Všechny jsou v `web/zkousky/hra.mjs`:

- **Souřadnice kliknutí v menu** (`MENU`), jen pro `--novy-hrdina`. Po změně menu přečíst nové
  ze snímku `<jméno>-24.png` (levý horní roh je 0,0; okno 1917×915).
- **Texty zpráv serveru**, podle kterých se pozná start hry, rasa a souhrn vlny (`Hra zacina!
  Tvoje arena:`, `Stavis za rasu`, `Vlna N (`).
- **Řádky klienta, na které zkouška čeká** (`net: parked at character select`, `net: in world
  as`).
- **Jméno tlačítka lobby** (`HeroDefenseLobbyMain`) a vývojářské příkazy (`DEV;gold`,
  `DEV;build`, `DEV;jump`, `DEV;tp`, `DEV;end`; zdroj `src/hd_hooks.cpp` v modulu).
- **Známé řádky chyb** (`ZNAME_CHYBY`): nový řádek `ERROR`, který je v pořádku, se přidá sem;
  jinak zkouška neprojde. Totéž pro výjimky stránky (`ZNAME_VYJIMKY`; dnes jen odmítnutý zámek
  kurzoru ve skrytém Chrome při rozhlížení myší).
- **Řádky klienta, které zkouška počítá** (`audio: held mix released`, `terrain: tile … reloads
  after its release`, `browser collider build exceeded`).

Když `DEV;end` neproběhne (zkouška spadne dřív), zůstane na serveru rozehraná hra a další zkouška
neprojde bodem „lobby a start hry“. Hru ukončí správce hry příkazem `DEV;end` z vývojářského okna
addonu, nebo restart herního serveru (`hd restart`, místně `Restart serveru.bat`). Dokud je hrdina
ve světě (prohlížeč zkoušky ještě běží), hra pokračuje sama: 8. 12. 2026 tak na hostingu po
zaseknuté zkoušce skončila za 7 minut prohrou ve vlně 11 a zapsala se do žebříčku (tabulky
`hd_game` a `hd_game_player`), což `DEV;end` nedělá.

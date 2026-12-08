# Klient Hero Defense v prohlížeči (větev `web_client`)

Cíl: stejný klient jako `benilla.exe`, přeložený do WebAssembly, aby se Hero Defense dalo hrát
v záložce prohlížeče bez instalace. Grafika přes WebGPU (Chrome a Edge na Windows).

Vzor je [wenilla](https://github.com/Arnesen/wenilla): Benilla pro WoW 1.12 převedená do prohlížeče
(licence MIT nebo Apache 2.0, stejně jako tento klient). Náš klient pro 3.3.5a je ze stejného
základu, takže její řešení přebíráme a upravujeme. Co je převzaté, je u souboru uvedeno.

**Data Blizzardu:** prohlížeč si soubory hry stahuje ze serveru stránky. Kdo takový server
pustí do sítě, data šíří. Server pro prohlížeč proto smí běžet jen na tomto počítači (zkoušky)
nebo za přihlášením pro kamarády, nikdy veřejně. Platí to i na hostingu.

**Stav (4. 12. 2026):** v prohlížeči se dá přihlásit, vybrat hrdinu a odehrát hru Hero Defense
i se zvukem. Server stránky umí běžet pro kamarády v domácí síti, ve VPN i na hostingu:
přihlášení herním účtem a HTTPS (fáze 3). Soubory hry si prohlížeč stáhne najednou a uloží,
takže nový hráč je i na pomalejším připojení ve hře asi za minutu a půl a příště už nestahuje
skoro nic (fáze 4). Vyzkoušené je to jen na počítači, kde server běží; z jiného počítače a na
hostingu zatím ne.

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

`tools/`, `web/dist/` a `web/dist-hraci/` jsou v `.gitignore`. Sestavení stránky (z Git Bash):

```
web/build.sh                         # vývojové sestavení do web/dist (první desítky minut, další asi 2 minuty)
web/build.sh play web/dist-hraci     # hráčské sestavení do vlastní složky (celé asi 7 minut)
web/build.sh release web/dist-hraci  # totéž profilem release (nejdelší překlad, nevyzkoušeno)
```

První parametr je profil cargo, druhý cílová složka. Skript přeloží `benilla-web` pro
`wasm32-unknown-unknown` s grafikou přes WebGPU, pustí `wasm-bindgen` a do cílové složky dá
`index.html`, `benilla_web.js`, `benilla_web_bg.wasm` a `wasi_stubs.js`.

Vedle klienta a jeho skriptu uloží i zabalené kopie (`.br` a `.gz`; `brotli` a `gzip` jsou
v Git for Windows). Server stránky je prohlížeči vydá místo původních souborů:

| Sestavení | Klient | Po síti (brotli) | Po síti (gzip) |
|---|---|---|---|
| vývojové (`web/dist`), s ladicími kontrolami | 183 MB | 18 MB | 30 MB |
| hráčské (`web/dist-hraci`, profil `play`) | 221 MB | 19 MB | 34 MB |

Zabalené kopie dělá skript při každém sestavení znovu. Kdo klienta přeloží jinak, musí je smazat
nebo udělat znovu, jinak server vydává klienta z minula; server na to při startu upozorní
(„zabalená kopie klienta je starší než klient“).

Jen kontrola překladu, bez sestavení stránky:

```
WASI_SDK="$(pwd -W)/tools/wasi-sdk" cargo check --target wasm32-unknown-unknown -p benilla-app --no-default-features
```

## Jak spustit

Stránku i data vydává `benilla-web-host` (`cargo build -p benilla-web-host`). Protože vydává data
hry, běží jen ve dvou podobách: pro zkoušky na tomto počítači, nebo pro kamarády za přihlášením.

### Na tomto počítači (vývoj a zkoušky)

Bez přepínačů poslouchá server jen na tomto počítači a přihlášení k němu nechce. Jinou adresu než
`127.0.0.1` odmítne a odpovídá jen na dotazy poslané na `127.0.0.1` nebo `localhost`.

```
M=E:/Git_projects/HeroDefenseWotlk/azerothcore/modules/mod-hero-defense
target/debug/benilla-web-host.exe --www web/dist --data "E:/Git_projects/World.of.Warcraft.3.3.5a/Data" --hd-assets "$M/assets" --hd-glue "$M/glue" --addons "$M/addon"
```

Potom v Chromu nebo Edge otevřít `http://127.0.0.1:8090/`. Do deseti sekund je vidět přihlašovací
obrazovka Hero Defense. Přihlašuje se účtem herního serveru jako v `benilla.exe`.

Herní server musí běžet. Prohlížeč neumí TCP, takže se k němu stránka nepřipojuje přímo, ale přes
server stránky, který spojení přeposílá. Ten vytáčí herní server na tomto počítači; když herní
server běží jinde, řekne mu to přepínač `--upstream <adresa>`. Z adresy realmu, kterou pošle
přihlašovací server, se v prohlížeči použije jen port.

V pracovní složce Hero Defense obojí udělá `Spustit web.bat` (zdroj v modulu serveru,
`tools\prostredi`): pustí server stránky ve vlastním okně a otevře stránku v Chromu. Adresu
herního serveru bere z `WOW_HOST` v `nastaveni.bat`, stejně jako klient pro Windows.

Spouštěč dává serveru složku stavu `web_kamaradi` (`--state`). Server si do ní zapisuje soubory,
na které se klient ptal jednotlivě, protože je neměl v zásobě (viz Zásoba souborů v části Jak to
funguje).

Zvuk prohlížeč pustí až po prvním kliknutí nebo stisku klávesy na stránce.

### Server pro kamarády

`Spustit web pro kamarady.bat` v pracovní složce Hero Defense (zdroj v modulu serveru,
`tools\prostredi`) pustí server stránky tak, aby se na něj dostali kamarádi z domácí sítě
a z Radmin VPN. Nic neinstalují: otevřou adresu v Chromu nebo Edge a přihlásí se herním účtem.

Co spouštěč potřebuje a dělá:

- Přeložený server stránky a sestavenou stránku. Bere `web\dist-hraci`, když je sestavená, jinak
  `web\dist`.
- Herní server podle `WOW_HOST` v `nastaveni.bat`, stejně jako klient pro Windows. U něj se
  ověřují jména a hesla a k němu se hráči připojují. Musí běžet a z tohoto počítače být dostupný.
  Nejkratší cesta je pouštět server stránky na počítači, kde běží i herní server.
- Poslouchá na portu 8443 (jiný port: proměnná `HDW_WEB_PORT`), tedy
  `--bind 0.0.0.0:8443 --auth --tls --state web_kamaradi`.
- Běží v okně, které se otevře: jsou v něm vidět přihlášení a zavřením okna se server vypne.
- Volitelně, hlavně pro hosting (řádky `set "…"` v `nastaveni.bat`): `HDW_WEB_CERT`
  a `HDW_WEB_KEY` pro certifikát, kterému prohlížeče věří, a `HDW_WEB_ALLOW` pro seznam sítí
  a adres, odkud smí přijít klient. Viz Na hostingu.

Po startu server vypíše, co kamarádům poslat:

```
benilla-web-host: https://127.0.0.1:8443/
  stranka: …\web\dist-hraci
  klient: 221 MB, po siti zabaleny na 19 MB (brotli) nebo 34 MB (gzip)
  zasoba: 3815 souboru pred startem (265 MB), 1568 na pozadi (96 MB), 59 klient hleda marne
  herni server: 127.0.0.1
  prihlaseni: hernim uctem (bez prihlaseni server nevyda nic nez prihlasovaci stranku)
  povolene site: 127.0.0.0/8, ::1, 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, …, 26.0.0.0/8, …
  certifikat: …\web_kamaradi\hd-web.crt
  otisk SHA-256: 63:E3:C3:…
  adresy pro kamarady:
    https://26.1.2.3:8443/ (Radmin VPN)
    https://192.168.1.20:8443/ (domaci sit)
```

**Brána firewall.** Port 8443 musí být zvenku dostupný. Při prvním spuštění se Windows zeptá,
jestli má program pustit do sítě: povolit i pro veřejné sítě, protože Radmin VPN mezi ně Windows
obvykle řadí. Druhá možnost je přidat pravidlo jen pro tento port a jen pro domácí sítě a Radmin
VPN, v příkazovém řádku správce a před prvním spuštěním:

```
netsh advfirewall firewall add rule name="Hero Defense - web (8443)" dir=in action=allow protocol=TCP localport=8443 remoteip=26.0.0.0/8,192.168.0.0/16,10.0.0.0/8,172.16.0.0/12
```

Vyzkoušené není ani jedno: server zatím jinde než na `127.0.0.1` neposlouchal. Porty herního
serveru (3724 a 8085) hráči v prohlížeči nepotřebují, mluví jen se serverem stránky.

**Co udělá kamarád:**

1. Připojí se do stejné sítě Radmin VPN (nebo je ve stejné domácí síti).
2. V Chromu nebo Edge otevře adresu, kterou server vypsal, i s `https://` a portem.
3. Poprvé prohlížeč ukáže varování „Vaše připojení není soukromé“, protože certifikát si server
   vystavil sám. V Chromu: **Rozšířená nastavení** a pak **Pokračovat na web … (nespolehlivý)**.
   Prohlížeč si volbu pamatuje.
4. Přihlásí se jménem a heslem herního účtu. Do hry už je znovu nepíše, klient se jimi přihlásí
   sám a pokračuje na výběr hrdiny.

Kdo chce mít jistotu, že mluví se správným serverem, porovná otisk certifikátu v prohlížeči
(kliknutí na „Nezabezpečeno“ v řádku adresy, podrobnosti certifikátu, otisk SHA-256) s otiskem,
který server vypsal při startu.

**Certifikát.** Server si ho vystaví při prvním spuštění a uloží do složky stavu `web_kamaradi`:

| Soubor | Co to je |
|---|---|
| `hd-web.crt` | certifikát; smí ke kamarádům |
| `hd-web.key` | soukromý klíč; **nikomu nedávat, nesmí do gitu** |
| `hd-web.txt` | do kdy certifikát platí a pro která jména a adresy je vystavený |
| `hd-web-nauceno.txt` | soubory, na které se klienti ptali jednotlivě (Zásoba souborů v části Jak to funguje); nic tajného |

Platí dva roky a 14 dní před koncem si server vystaví nový (kamarádi pak varování potvrdí znovu).
Je vystavený pro adresy, které počítač měl při prvním spuštění. Když se adresa změní, server na to
při startu upozorní; varování prohlížeče jde potvrdit i tak a nový certifikát vystaví přepínač
`--tls-new`. Certifikát není certifikační autorita: ani s uniklým klíčem jím nejde podepsat
certifikát pro jinou stránku.

**Stahování.** Soubory hry si stránka stáhne najednou, v jednom zabaleném proudu, a uloží je do
úložiště prohlížeče (zásoba, viz Jak to funguje). Nový hráč stáhne asi 830 MB: 115 MB souborů,
bez kterých hra nezačne, 19 MB klienta a asi 695 MB na pozadí, když už hraje. Při dalším spuštění
se stahuje jen to, co se na serveru změnilo, obvykle skoro nic. Funguje to i u kamaráda, který
jen potvrdil varování prohlížeče; dřív takový hráč stahoval při každém spuštění všechno znovu,
protože mu Chrome nic neukládal do mezipaměti. Instalovat certifikát kvůli tomu už není potřeba.
V prohlížeči zásoba zabere asi 1,7 GB místa na disku.

Na pozadí se od 7. 12. 2026 stahuje skoro celý zmenšený klient (dřív 50 MB): dokud v zásobě byly
jen soubory z několika zkušebních her, četl klient za hry zbytek po jednom a u každého souboru se
hra na okamžik zastavila (první skutečná hra na hostingu: 464 souborů za sedm minut).

Změřeno ještě s menší zásobou, se stahováním omezeným na 20 Mbit/s a 30 ms na každý dotaz
(hráčské sestavení, hrdina u hradu); doba do hry se zvětšením zásoby nemění, roste jen stahování
na pozadí:

| | Výběr hrdiny | Ve hře (načítací obrazovka pryč) | Staženo |
|---|---|---|---|
| nový hráč | 1 min 12 s | 1 min 29 s | 187 MB |
| další spuštění | 12 s | 28 s | 0,1 MB |

Před zásobou trvala cesta nového hráče do hry 5 min 45 s a kolem 200 MB stahoval pokaždé.

**Pravidla serveru:**

- Bez přihlášení vydá jen přihlašovací stránku. Klient, data hry, soubory Hero Defense i spojení
  na herní server chtějí platné sezení.
- Heslo ověřuje u přihlašovacího serveru hry stejným přihlášením jako klient (SRP6). Nikam se
  neukládá a v logu není.
- Každý třetí špatný pokus z jedné adresy ji zamkne: třetí na 2 minuty, šestý, devátý a další
  na 15 minut. Během zámku neprojde ani správné heslo. Počítadlo smaže správné přihlášení nebo
  půl hodiny bez špatného pokusu. Ze všech adres dohromady projde nejvýš 40 špatných pokusů za
  5 minut, potom server přihlašování na chvíli odmítá všem.
- Sezení drží cookie, kterou stránka nevidí. Platí 12 hodin od poslední činnosti a po dobu, kdy
  běží hra; jedno sezení smí mít nejvýš 6 spojení do hry najednou. Restart serveru stránky
  všechna sezení zruší, hráči se přihlásí znovu.
- Spojení přijímá jen z domácích sítí, z VPN (Radmin VPN, Tailscale) a z tohoto počítače, ostatní
  zavře dřív, než cokoli přečte. Seznam jde nahradit přepínačem `--allow` (lze opakovat): síť
  uvnitř těchto rozsahů, nebo jednotlivá adresa, i veřejná (adresa kamaráda). Širší veřejný
  rozsah server odmítne. Přepínač `--public` (jen s `--auth --tls`, ne s `--allow`) pustí
  všechny adresy: data pak chrání jen přihlášení a zamykání po špatných heslech.
- Mimo tento počítač poslouchá jen s `--auth --tls` zároveň. Dotaz poslaný na port bez HTTPS
  přesměruje na HTTPS.

Server je určený pro pár kamarádů. Vydává data hry, takže **bez přihlášení nesmí vydat nic**;
s `--public` na tom stojí všechno, proto patří k silným náhodným heslům účtů.

Přepínače `benilla-web-host` navíc k těm z předchozí části:

| Přepínač | Význam |
|---|---|
| `--bind <adresa:port>` | kde poslouchat; výchozí `127.0.0.1:8090` |
| `--auth` | přihlášení herním účtem |
| `--tls` | HTTPS; bez `--tls-cert` s vlastním certifikátem ve složce `--state` |
| `--tls-cert <soubor>` | certifikát, kterému prohlížeče věří, i s mezilehlými (PEM, `fullchain.pem`); místo vlastního |
| `--tls-key <soubor>` | soukromý klíč k `--tls-cert` (PEM, `privkey.pem`) |
| `--state <složka>` | složka stavu: vlastní certifikát s klíčem a naučený seznam souborů; jde dát i serveru bez přihlášení |
| `--tls-name <jméno>` | další jméno nebo adresa do certifikátu (lze opakovat) |
| `--tls-new` | vystaví nový certifikát, i když uložený ještě platí |
| `--allow <síť nebo adresa>` | odkud smí přijít klient, třeba `26.0.0.0/8` nebo adresa kamaráda (lze opakovat) |
| `--public` | klient smí přijít odkudkoli; jen s `--auth --tls`, nejde s `--allow` |

### Na hostingu

Na pronajatém počítači běží totéž co doma: databáze, přihlašovací a herní server a server
stránky. Vyzkoušené je to na Linuxu; na hostingu s Windows ne.

**Linux (vyzkoušeno 7. 12. 2026).** Na VPS s Ubuntu 24.04 LTS (2 jádra, 8 GB paměti) se herní
server i server stránky přeložily beze změny zdrojáků (clang 18, Rust podle
`rust-toolchain.toml`) a z prohlížeče přes internet prošla celá hra: přihlášení novým účtem,
nový hrdina, lobby, start, vlny a konec hry. Postup založení, služby a příkaz `hd`, kterým se
tam všechno ovládá, jsou v modulu Hero Defense: `tools/prostredi/linux/CTI_ME.md`. Místo
spouštěčů `.bat` a `nastaveni.bat` tam jsou služby systému a soubor `/srv/hd/nastaveni` se
stejnými jmény (`HDW_WEB_PORT`, `HDW_WEB_ALLOW`, `HDW_WEB_CERT`, `HDW_WEB_KEY`) a navíc
`HDW_WEB_VEREJNA`. Stránka se
sestavuje dál na Windows (`web/build.sh play web/dist-hraci`) a na hosting se nahrává hotová;
tam se překládá jen server stránky.

**Jaký počítač.** Dvě jádra a 8 GB paměti stačí: obsazeno je 3,2 GB (herní server 2,0 GB,
databáze 0,7 GB, server stránky 0,1 GB), takže 4 GB jsou na hraně. Herní server bere 50–60 %
jednoho jádra, i když nikdo nehraje, a 70–78 % při zátěžové zkoušce `DEV;stress` (8 arén,
896 věží, 280 nepřátel); tick mapy při ní zůstal na 10 ms. Osm skutečně připojených hráčů
změřeno není. Grafickou kartu hosting nepotřebuje, hra se kreslí u hráče. Záleží na rychlosti
odesílání: nový hráč stahuje 830 MB, z toho 695 MB na pozadí za hry. Seznam zásoby
(`web/zasoba.txt`) kopíruje ke stránce `hd aktualizovat`.

**Nový klient na hosting.** Po změně programu klienta se stránka sestaví na Windows
(`web/build.sh play web/dist-hraci`) a složka se nahraje na hosting místo staré. Server stránky se
kvůli tomu pouštět znovu nemusí: soubory stránky čte z disku při každém dotazu a prohlížeč pozná
nového klienta podle času změny a velikosti souboru, takže si ho hráč při příštím otevření
stránky stáhne sám (19 MB). Rozehranou hru to nepřeruší, ta běží s klientem, kterého už prohlížeč
načetl. Složka se nahrává vedle staré a přejmenuje se až hotová, aby hráč nedostal půlku starého
a půlku nového sestavení; stará zůstane jako záloha. Příkazy jsou v
`tools/prostredi/linux/CTI_ME.md` modulu (část Nahrání nového klienta pro prohlížeč). Vyzkoušeno
7. 12. 2026: nahrání trvalo minutu, zkušební účet potom dostal nového klienta a prošel do hry.

**Co tam musí být:**

- Přeložený herní server s modulem, databáze, mapy serveru a `benilla-wotlk-web` s přeloženým
  `benilla-web-host` a se sestavenou stránkou `web/dist-hraci`. Na Linuxu se herní server
  a server stránky překládají na místě (čtvrt hodiny a 2 minuty), na Windows stačí zkopírovat
  přeložené.
- Data hry 3.3.5a. Stačí zmenšený klient (`klient\WoW\Data`, 1,5 GB), pokud vznikl
  z aktuální verze hry (`Zmensit klienta.bat`): proti seznamu zásoby mu 7. 12. 2026 chybělo
  12 souborů a hra žádný z nich nepotřebuje. Server stránky při startu vypíše, kolik souborů ze
  zásoby v datech našel a kolik ne (`zasoba: …`). Plná složka `Data` (17 GB) funguje taky.
- Server stránky se připojuje k hernímu serveru na témže počítači: na Windows
  `set "WOW_HOST=localhost:3724"` v `nastaveni.bat`, na Linuxu to dělá `web_start.sh` sám.
  S adresou cizího serveru by hráče posílal na něj.

**Síť.** Zvenku má být dostupný jediný port, port stránky (výchozí 8443; `HDW_WEB_PORT=443` dá
adresu bez čísla portu). Hráči v prohlížeči mluví jen se serverem stránky a ten se k hernímu
serveru připojuje uvnitř počítače. Porty herního serveru (3724 a 8085) otevřít jen tehdy, když
mají hrát i hráči s klientem pro Windows; port databáze nikdy. Klient pro Windows potřebuje
v `acore_auth.realmlist` adresu hostingu (jak, je v `CTI_ME.md`); hráčům v prohlížeči na adrese
realmu nezáleží, berou z ní jen port.

**Kdo se smí připojit.** Server vydává data hry, takže ani na hostingu je nesmí dostat nikdo bez
účtu. Tři cesty:

- **VPN.** Hosting i kamarádi jsou v jedné síti VPN. Adresy Radmin VPN, Tailscale a soukromé
  rozsahy, které používá WireGuard nebo ZeroTier, server přijímá sám od sebe, a z internetu se
  na něj nikdo jiný nedostane.
- **Seznam adres.** Bez VPN: `HDW_WEB_ALLOW` s veřejnými adresami kamarádů oddělenými mezerou,
  například `set "HDW_WEB_ALLOW=88.1.2.3 90.4.5.6"`; na Linuxu je přidává a ubírá
  `hd povolit <adresa>` a `hd zakazat <adresa>`. Server pak přijímá spojení jen z nich.
  Kamarád, kterému se adresa mění (většina domácích připojení), se po změně nepřipojí, dokud se
  seznam neupraví a server stránky nepustí znovu.
- **Všem.** Na Linuxu `hd verejna zapnout` (v `/srv/hd/nastaveni` `HDW_WEB_VEREJNA="1"`, server
  stránky dostane `--public` a firewall otevře port stránky všem); zpět `hd verejna vypnout`.
  Připojí se kdokoli, ale bez přihlášení herním účtem dostane jen přihlašovací stránku, a tři
  špatná hesla z jedné adresy ji zamknou (pravidla výše). Účty proto jen s náhodným heslem.

U prvních dvou cest patří stejné omezení i do brány firewall hostingu (na Windows pravidlo pro port stránky
s `remoteip=`, na Linuxu ho do `ufw` zapisuje `hd povolit`), aby cizí spojení neodmítal až
server stránky.

**Zkušební účet.** Účet `hdtest` má práva GM a heslo stejné jako jméno; používají ho zkoušky
a je v této dokumentaci. Na hosting nepatří: s novou databází tam není, a kdo databázi přenáší,
ten mu před otevřením serveru kamarádům změní heslo (na konzoli herního serveru
`account set password hdtest <nové> <nové>`), nebo ho smaže (`account delete hdtest`).

**Certifikát.** Dvě možnosti:

- **Vlastní** (výchozí, nic se nenastavuje). Kamarád poprvé potvrdí varování prohlížeče.
  Na stahování to vliv nemá, zásoba funguje i tak.
- **Důvěryhodný**, když má hosting doménu. Vydá ho třeba Let's Encrypt. Na Linuxu to celé udělá
  `certifikat.sh <doména>` z modulu (certbot; port 80 otevře jen na dobu vydání a obnovy,
  certifikát obnovuje sám a server stránky po obnově pustí znovu). Na Windows je k tomu potřeba
  program, který certifikát uloží jako soubory PEM (například win-acme), nejlépe s ověřením přes
  DNS, a cesty k souborům patří do `nastaveni.bat`:

  ```
  set "HDW_WEB_CERT=C:\cesta\fullchain.pem"
  set "HDW_WEB_KEY=C:\cesta\privkey.pem"
  ```

  Server je čte jen při startu: po obnově certifikátu (u Let's Encrypt jednou za dva až tři
  měsíce) je potřeba ho pustit znovu. Soukromý klíč nesmí do gitu. Kamarádi pak otevírají
  `https://<doména>:<port>/` bez varování.

**Spuštění.** Na Linuxu se služby pouštějí samy po startu počítače (`hd stav`, `hd spustit`).
Na Windows `Spustit databazi.bat`, `Spustit realm.bat`, `Spustit server.bat` a nakonec
`Spustit web pro kamarady.bat`; ten před startem vypíše, jaký certifikát a jaké povolené adresy
použije. Servery tam běží v oknech přihlášeného uživatele: po restartu hostingu je potřeba
pustit je znovu.

**Co zkontrolovat napoprvé:** z počítače kamaráda otevřít adresu, přihlásit se a dojít do hry;
ve výpisu serveru stránky (`hd log web`) má být vidět přihlášení a řádek
`zasoba: … souboru, … MB`. Z adresy, která povolená není, se stránka nesmí načíst vůbec.

## Jak zkoušet bez okna

`web/zkouska.mjs` pustí skrytý Chrome, otevře stránku, zapíše konzoli, výjimky a chyby sítě do
logu a uloží snímek. Potřebuje jen Node 24 a nainstalovaný Chrome.

Celou hru odehraje a sama vyhodnotí regresní zkouška `node web/zkousky/hra.mjs`, která je nad
tímto nástrojem postavená; její kroky, vyhodnocení a spuštění proti hostingu popisuje
[WEB_ZKOUSKA.md](WEB_ZKOUSKA.md). Tady jsou přepínače nástroje samotného.

```
node web/zkouska.mjs --url http://127.0.0.1:8090/ --sekund 30 --snimek ../snimky/web_login.png --log ../web_run.log
```

Další přepínače (čas za zavináčem je sekunda od otevření stránky, přepínače jdou opakovat):

| Přepínač | Co udělá |
|---|---|
| `--snimky 10,20` | snímky i v průběhu (`web_login-10.png`, `web_login-20.png`) |
| `--klik 640,381@10` | kliknutí myší na souřadnice |
| `--text "hdtest@12"` | napsání textu |
| `--text-soubor heslo.txt@12` | napíše první řádek souboru: heslo tak není v příkazové řádce a do logu jde u psaní vždy jen počet znaků |
| `--cekej "net: in world as@30"` | ve 30. sekundě počká, až konzole stránky vypíše řádek s tímto textem (když už ho vypsala, nečeká), a o dobu čekání posune všechny další kroky i konec zkoušky. Scénář tak nezávisí na tom, jak dlouho se stránka stahuje. Nejdéle čeká `--cekej-nejdyl` sekund (výchozí 180) |
| `--klavesa Enter@14` | stisk klávesy |
| `--drz KeyW,2@40` | podržení klávesy na 2 sekundy (chůze dopředu) |
| `--pohyb 100,212` | od 100. do 212. sekundy vodí hrdinu jako hráč v boji: běhá tam a zpět, na koncích se otáčí klávesami a při běhu se rozhlíží tažením myši, pomalu i prudce. Běží souběžně s ostatními kroky; do chatu se v té době nepíše. Třetí číslo je doba běhu rovně na začátku (`--pohyb 100,212,4`). Skrytý Chrome nedá stránce zámek kurzoru (v logu `WrongDocumentError … pointer lock`), pohled se otáčí i bez něj |
| `--js "výraz@20"` | vyhodnotí výraz JavaScriptu na stránce a výsledek zapíše do logu |
| `--skryj 40,115` | od 40. do 115. sekundy je v popředí jiná záložka, stránka je skrytá |
| `--sirka`, `--vyska` | velikost okna |
| `--velikost 2560x1080@20` | ve 20. sekundě změní velikost okna, jako když ho hráč roztáhne (lze opakovat) |
| `--profil <složka>` | profil prohlížeče; výchozí je `%TEMP%\hd-web-zkouska-profil` |
| `--rychlost 20` | zpomalí stahování na 20 Mbit/s (odesílání na čtvrtinu), jako přes internet |
| `--odezva 30` | přidá ke každému dotazu HTTP 30 ms |
| `--cpu 60,80` | od 60. do 80. sekundy zaznamená profil procesoru stránky: soubor `.cpuprofile` vedle logu (otevře ho záložka Performance v nástrojích Chrome) a do logu přehled funkcí, ve kterých mizí čas |
| `--fps 60,80` | od 60. do 80. sekundy měří časy mezi snímky stránky a do logu zapíše počet snímků za sekundu, medián a nejdelší snímek (lze opakovat, úseky se nesmí překrývat) |
| `--zaseky 84,244` | od 84. do 244. sekundy hledá záseky: snímky delší než 50 ms (jiný práh jako třetí číslo, `--zaseky 84,244,100`). U každého vypíše, kdy byl, jak dlouho trval, kolik z toho stránka pracovala a ve kterých funkcích klienta; nakonec součet přes všechny záseky. Profil uloží vedle logu jako `.zaseky.cpuprofile`. Nejde ve stejném úseku jako `--cpu`. Snímky stránky během pořizování snímku obrazovky (`--snimky`) nepočítá, jen je vypíše. Ve stejném úseku počítá i propady: snímky za sekundu po půlsekundách (totéž, co ukazatel v rohu stránky), medián, nejnižší půlsekundu a kolik jich spadlo pod 60 % mediánu (řádek `pulsekundy …`; jinou hranici ve snímcích za sekundu dá čtvrté číslo, `--zaseky 84,244,50,70`). K propadům vypíše, kolik milisekund na snímek stály jednotlivé funkce klienta v propadech, kolik za celé měření a rozdíl, seřazené podle rozdílu |
| `--prepinac "<přepínač>"` | další přepínač pro Chrome (lze opakovat) |

Přihlášení bez psaní: adresa `http://127.0.0.1:8090/?user=hdtest&pass=hdtest&char=Hdvalecnik`
přihlásí účet a vejde s postavou do světa. Je to jen pro zkoušky: jméno a heslo jsou v adrese
vidět a zůstanou v historii prohlížeče. Stránka to povolí (`dev_query_creds`) jen u serveru bez
přihlášení, tedy na tomto počítači; u serveru pro kamarády se jméno a heslo z adresy nepoužijí.

Na konci log řekne, kolik se stáhlo, pět největších odpovědí a kolik odpovědí vzal prohlížeč
z mezipaměti (`sit: …`, `sit nejvic: …`).

Příkazy ve hře jdou psát do chatu, třeba kliknutí na tlačítko lobby:

```
--klavesa Enter@50 --text '/run HeroDefenseLobbyMain:Click()@51' --klavesa Enter@53
```

Výkon při zátěži se měří zátěžovou zkouškou serveru: `DEV;stress` v lobby postaví 896 věží
a pustí 280 nepřátel, `DEV;reset` a `DEV;demolish` po ní uklidí. Účet musí mít práva GM.

```
node web/zkouska.mjs --url "http://127.0.0.1:8090/?user=hdtest&pass=hdtest&char=Hdvalecnik" --sekund 130 \
  --klavesa Enter@50 --text '/run SendAddonMessage("HD","DEV;stress","PARTY")@50.5' --klavesa Enter@54 \
  --fps 80,100 --cpu 84,99 \
  --klavesa Enter@102 --text '/run SendAddonMessage("HD","DEV;reset","PARTY")@102.5' --klavesa Enter@113 \
  --klavesa Enter@114 --text '/run SendAddonMessage("HD","DEV;demolish","PARTY")@114.5' --klavesa Enter@125 \
  --log ../web_vykon.log --snimek ../snimky/web_vykon.png
```

Při nízkém počtu snímků se do chatu píše pomalu, proto mají příkazy na úklid tolik času.

Na co si dát pozor:

- Skrytý Chrome si mezi běhy pamatuje úložiště i mezipaměť. Zkouška nového hráče chce prázdný
  profil (`--profil` s novou složkou).
- Zásoba souborů zůstává v profilu taky. `?zasoba=smaz` v adrese ji před startem smaže a stáhne
  znovu, `?zasoba=0` ji vypne a klient čte každý soubor zvlášť jako před fází 4 (tak se sbírá
  seznam souborů pro zásobu). Stav zásoby vypíše
  `--js "JSON.stringify(window.__benilla_zasoba_stav)@60"`: `zasahu` je počet souborů přečtených
  ze zásoby, `mimo` počet těch, pro které musel klient na server.
- Měření snímků (`--fps`) ruší všechno, co na počítači zatěžuje grafickou kartu. Spolehlivější
  než počet snímků je čas procesoru na snímek z `--cpu`.
- Výpis `--zaseky` má u každého záseku dvě čísla, například `167 ms (prace 14 ms)`. Když je
  práce skoro celá doba záseku, zdržel se klient sám a pod řádkem jsou funkce, ve kterých to bylo
  (čtení souboru, rozbor modelu). Když je práce malá, stránka čekala na prohlížeč: typicky na
  překlad shaderu, který při tom klient ohlásí řádkem `pipeline compiled LIVE`.
- Pořízení snímku obrazovky (`--snimky`) zaměstná prohlížeč. Když klient právě v tu chvíli
  synchronně čte soubor ze zásoby, čeká na něj 90 až 320 ms (ve výpisu `createObjectURL` pod
  `fetch_sync`). Hráč tohle nezažije, je to rušení měřením; `--zaseky` proto snímky stránky
  během focení nepočítá a vypíše je zvlášť (`pri snimku obrazovky v 220.1 s: 317 ms`).
- Opravy záseků jdou v adrese vypnout, aby šlo měřit s nimi a bez nich: `?shadery=0` vrátí
  překlad shaderů uvnitř snímku, `?cteni=0` čtení souborů uvnitř snímku. Kolik překladů
  shaderů běží, řekne `--js "JSON.stringify(window.__benilla_pipeline.stav)@60"` (`spusteno`,
  `hotovo`, `selhalo`). `?mereni=0` schová ukazatel snímků v rohu.
- Chrome si přeložené shadery pamatuje v profilu (`Default/DawnWebGPUCache`,
  `GPUPersistentCache`). Zkouška hráče, který hraje poprvé, chce tyhle složky pryč, nebo nový
  profil.
- Stav zvuku vypíše `--js "JSON.stringify(window.__benilla_audio)@60"`: `state` má být `running`
  a `peak` nad nulou znamená, že do výstupu jde zvuk.
- Zkušební účet `hdtest` má práva GM a takový účet herní server za nečinnost neodpojuje. Zkoušku
  skryté záložky dělat s účtem bez práv.
- Souřadnice kliknutí jsou v bodech stránky, levý horní roh je 0,0 (jako na snímku).

### Zkouška serveru pro kamarády

Server pro kamarády jde zkoušet i na tomto počítači, když poslouchá na `127.0.0.1` (pak se na něj
nikdo jiný nedostane a firewall se neptá). Certifikát si uloží do složky mimo repozitář:

```
target/debug/benilla-web-host.exe --bind 127.0.0.1:8443 --auth --tls --state <složka> --tls-name hd.test --www web/dist-hraci --data … --hd-assets … --hd-glue … --addons …
```

Zkouška jako nový kamarád (prázdný profil, jméno `hd.test` vede na tento počítač):

```
node web/zkouska.mjs --url https://hd.test:8443/ --profil <nová složka> --sekund 80 \
  --prepinac "--host-resolver-rules=MAP hd.test 127.0.0.1" \
  --text "thisisunsafe@2.6" \
  --js "(() => { document.getElementById('ucet').focus(); return 'pole'; })()@6" \
  --text "hdtest@6.8" --klavesa Tab@7.5 --text "hdtest@8.3" --klavesa Enter@9.5 \
  --klavesa Enter@40 --snimek ../snimky/web_kamarad.png --log ../web_kamarad.log
```

- `thisisunsafe` napsané na stránce s varováním je totéž jako Rozšířená nastavení a Pokračovat
  na web. Druhý běh se stejným profilem už varování neukáže.
- Formulář jde vyplnit i najednou a rovnou vybrat postavu:
  `--js "(() => { window.__benilla_env.char = 'Hdvalecnik'; const f = document.querySelector('#prihlaseni form'); f.username.value = 'hdtest'; f.password.value = 'hdtest'; f.requestSubmit(); return 'odeslano'; })()@3"`.
- Výrazy pro `--js` balit do `(() => { … })()`: `const` na nejvyšší úrovni zůstává mezi
  vyhodnoceními a druhý výraz se stejným jménem skončí chybou.
- Prohlížeč, který certifikátu věří (a proto ukládá do mezipaměti), nahradí přepínač
  `--prepinac "--ignore-certificate-errors-spki-list=<otisk klíče>"`. Otisk klíče:
  `openssl x509 -inform der -in hd-web.crt -pubkey -noout | openssl pkey -pubin -outform der | openssl dgst -sha256 -binary | openssl base64`.
  S tímto přepínačem Chrome nepředává stránce klávesy a kliknutí ze zkoušky (`--text`,
  `--klavesa`, `--klik`); formulář vyplnit přes `--js` a klávesu poslat jako událost z `--js`.
- Bez prohlížeče: `curl -k --resolve hd.test:8443:127.0.0.1 https://hd.test:8443/…`. Přihlášení je
  `POST /api/login` s tělem `{"user":"…","pass":"…"}` a hlavičkou
  `Content-Type: application/json`; odpověď nastaví cookie sezení. Hlavička `Origin`, pokud ji
  dotaz má, musí být adresa serveru (`https://hd.test:8443`), u `/ws` je povinná.
- Zkoušky serveru samotného (přihlášení, zamykání, sezení, certifikát, povolené sítě,
  přesměrování): `cargo test -p benilla-web-host`.

## Jak to funguje

- **Vstup.** `crates/benilla-web` je tenká knihovna pro stránku: nastaví výpis pádů do konzole
  a zavolá `benilla_app::run`, stejně jako `benilla.exe`. Stránka je `web/index.html`.
- **Data hry.** V prohlížeči není disk. `Chain` (`benilla-formats/src/chain_web.rs`) proto místo
  archivů MPQ čte ze serveru stránky: `GET /data/<jméno souboru>`, `HEAD` pro dotaz na existenci,
  `/data/__index` pro seznam jmen a `/data/__locale` pro jazyk instalace. Čte se synchronně
  (`XMLHttpRequest`), protože klient čte data uprostřed snímku na desítkách míst. Většinu souborů
  ale klient ze serveru jednotlivě nečte, má je v zásobě (níže). Výjimka je čtení modelů a textur
  přes `AssetServer` (`MpqAssetReader` v `benilla-assets`): to čekat umí, a tak od changelogu 36
  čte přes `Chain::read_async` a stránka mu soubor vrátí jako slib
  (`window.__benilla_zasoba_cti` v `web/zasoba.js`, ze zásoby nebo ze serveru). Snímek mezitím
  běží dál; synchronní čtení tu stálo desítky milisekund na každý nový model.
- **Soubory Hero Defense** mimo archivy (modely, menu, addon) vydává server pod `/hd/assets`,
  `/hd/glue` a `/hd/Interface/AddOns`. Klient je čte přes `benilla_formats::web::read_loose`;
  jména porovnává server bez ohledu na velikost písmen. Seznam addonů a jejich souborů bere klient
  z výpisu složky `/hd/__list/…`, na Windows prochází složku na disku.
- **Síť.** `benilla-protocol::transport` schovává spojení za typ `Conn` se dvěma těly: na Windows
  `TcpStream`, na stránce WebSocket na `/ws/<port>` serveru stránky (převzato z wenilly). Server
  stránky (`benilla-web-host`, `ws.rs`) na druhém konci otevře TCP na přihlašovací (3724) nebo
  herní (8085) server a bajty přeposílá oběma směry; jiný port odmítne. Protokol hry (SRP6,
  šifrování hlaviček) se nemění a herní server o prohlížeči neví. Čtení ze spojení je `async`: na
  Windows ho dál dělá vlákno sítě, na stránce úloha (`spawn_local`), protože stránka vlákna nemá.
  Odesílání na stránce odbavuje jednou za snímek systém `web_writer_pump` (`net.rs`).
- **Přihlášení k serveru stránky** (`benilla-web-host`, `auth.rs`; jen s `--auth`). Stránka se
  nejdřív zeptá na `/api/session`. U serveru s přihlášením ukáže formulář a jméno s heslem pošle
  na `POST /api/login`. Server je ověří tak, že se jimi sám přihlásí k přihlašovacímu serveru hry
  (SRP6, `benilla_protocol::logon`), a při úspěchu založí sezení: náhodný klíč v cookie
  `__Host-hd_sezeni` (`HttpOnly`, `Secure`, `SameSite=Strict`), sezení samotná drží jen v paměti.
  Všechny ostatní cesty včetně stránky s klientem prochází vrstvou `auth::gate`, která bez sezení
  odpoví 401. Ta také hlídá hlavičku `Origin` (dotaz z cizí stránky odmítne, u `/ws` ji vyžaduje)
  a v režimu bez přihlášení hlavičku `Host`. Stránka po přihlášení předá jméno a heslo klientovi
  v `window.__benilla_env`, ten se jimi přihlásí do hry a stránka je pak z paměti smaže.
- **HTTPS** (`tls.rs`, `listen.rs`; jen s `--tls`). WebGPU běží mimo `localhost` jen na stránce
  načtené přes HTTPS. Server si proto vystaví vlastní certifikát (ECDSA P-256, jen ověření
  serveru, žádná autorita) pro adresy tohoto počítače. Spojení přijímá vlastní posluchač: nejdřív
  zkontroluje adresu klienta proti povoleným sítím (`allow.rs`), potom udělá TLS a teprve pak
  spojení předá HTTP. Výchozí povolené sítě jsou soukromé rozsahy, rozsah Radmin VPN
  (`26.0.0.0/8`) a tento počítač. S `--tls-cert` a `--tls-key` použije server místo vlastního
  certifikát dodaný zvenku (`tls::provided`); čte ho jen při startu.
- **Zabalený klient** (`static_site.rs`). Když vedle souboru leží kopie `.br` nebo `.gz`
  a prohlížeč ji umí, server pošle ji. U klienta (`.wasm`) přidá hlavičku `X-Hd-Velikost`
  s velikostí před zabalením, ze které stránka počítá procenta stahování.
- **Zásoba souborů** (`benilla-web-host`, `zasoba.rs`; stránka `web/zasoba.js`). Tisíce dotazů
  na jednotlivé soubory jsou přes internet pomalé a prohlížeč je stránce s vlastním certifikátem
  neuloží do mezipaměti. Stránka si proto před startem klienta řekne o seznam
  (`GET /data/__zasoba`: jméno, velikost a značka každého souboru; které chce klient před startem
  a které stačí později; které na serveru nejsou) a všechno, co ještě nemá, si nechá poslat
  jedním proudem (`POST /data/__zasoba`), který server cestou zabalí. Soubory ukládá do úložiště
  prohlížeče (IndexedDB `hd-zasoba`, po kusech asi 8 MB). Klient se pak při každém čtení nejdřív
  zeptá stránky (`window.__benilla_zasoba`, voláno z `benilla_formats::web`): soubor ze zásoby
  dostane hned, u souboru, o kterém se ví, že na serveru není, se na server neptá vůbec, a jen
  pro neznámý soubor jde na server po staru. Soubory, které nejsou potřeba hned (modely a zvuky
  jednotek a vln), se stahují na pozadí, když už hra běží.
  - **Co se změnilo, pozná se podle značky:** u souboru z archivu je to otisk archivu, ze kterého
    je, u souboru Hero Defense z disku čas změny a velikost. Při dalším spuštění se stáhne jen to,
    čemu se značka změnila, a staré kusy se smažou. Otisk se počítá z obsahu archivu, takže
    restart serveru ani kopie složky `Data` jinam značky nemění. Po novém zmenšení klienta se
    znovu stáhnou všechny soubory z archivů, které se změnily (z největšího, `common.MPQ`, je
    čtvrtina zásoby); archiv se stejným výběrem souborů vyjde ze zmenšení stejný a nestahuje se
    z něj nic. Rozpis po archivech je v `tools/klient/CTI_ME.md` modulu serveru.
  - **Zásoba patří k prohlížeči, ne k účtu.** V jiném prohlížeči nebo profilu, v anonymním okně
    a po smazání dat stránek se stáhne celá znovu. Co si který hráč stáhl, píše server stránky do
    výpisu (`zasoba: … z … souboru, … MB`): 7. 12. 2026 na hostingu první spuštění 360 MB, druhé
    o deset minut později 23 MB, v anonymním okně znovu všechno.
  - **Seznam** je `web/zasoba.txt` (jména souborů, nad čarou `---` ty před startem, pod ní ty na
    pozadí); `web/build.sh` ho kopíruje ke stránce a server ho čte při startu. Jsou v něm jen
    jména, žádná data.
  - **Plnění ze zmenšeného klienta:** `node tools/klient/zasoba_webu.js` v modulu Hero Defense
    (repozitář serveru) přidá na pozadí všechny soubory zmenšeného klienta kromě těch, které hra
    skoro jistě nečte (textury postav, hlasy ras, zvuky kouzel, která hra nemá, menu, shadery).
    Zmenšený klient obsahuje jen to, co hra používá, takže seznam nezávisí na tom, co kdo
    odehrál. Pouští se po každém novém zmenšení klienta.
  - **Učení:** na co se klient zeptá jednotlivě, to si server zapíše do `hd-web-nauceno.txt` ve
    složce stavu a dalším hráčům to posílá na pozadí. Do seznamu stránky to přenese
    `web/zasoba_pridej.sh <složka stavu> [pred|pozadi]`; pak stránku sestavit nebo seznam
    zkopírovat k ní a server pustit znovu.
  - Když úložiště prohlížeče nejde použít, drží stránka zásobu jen v paměti a příště stahuje
    znovu. `?zasoba=0` zásobu vypne, `?zasoba=smaz` ji smaže a stáhne znovu.
- **Uložený klient.** Stejně se ukládá i klient sám (`benilla_web_bg.wasm`, úložiště Cache
  `hd-klient`): stránka se serveru jen zeptá, jestli se změnil (`HEAD`), a nezměněného vezme
  z úložiště. Uloženého klienta, který nejde přeložit, zahodí a stáhne znovu.
- **Skrytá záložka.** Záložce, která není vidět (jiná záložka v popředí, minimalizované nebo
  zakryté okno), prohlížeč nedává snímky a klient stojí. Herní server hráče po minutě bez paketů
  odpojí a ping se mu do toho nepočítá. Klient proto po dobu bez snímků posílá každých 20 s
  `CMSG_KEEP_ALIVE` z hodin, které jdou i na pozadí (`web_keepalive`, vlákno Worker). Po návratu
  na záložku klient zpracuje, co mezitím ze serveru přišlo.
- **Zvuk.** `sound/output/web.rs` (převzato z wenilly) je výstup přes Web Audio: mix se počítá na
  hlavním vlákně po kouscích 1024 vzorků a řadí se do přehrávání s předstihem 80 až 350 ms.
  Prohlížeč zvuk pustí až po prvním kliknutí nebo klávese. `window.__benilla_audio` ukazuje stav
  (`underruns`, `silence_ms`, `lead_ms`, `ahead_ms`, `hold`, `state`, `peak`). Po dobu načítací
  obrazovky vstupu do světa, když hraje hudba menu, si výstup namíchá 6 s dopředu (`hold_ahead`),
  protože načítání drží hlavní vlákno i stovky milisekund. Když načítání skončí, namíchaná zásoba
  se 3 s ztlumí na vlastní sběrnici (`GainNode`) a téma v mixéru se utne, aby nehrálo dvakrát
  (`release_ahead`); klient při tom napíše, kolik ticha zaznělo (`audio: held mix released: …
  0 underrun(s), 0 ms of silence while held`).
- **Nastavení spuštění.** Místo proměnných prostředí čte klient `window.__benilla_env` ze stránky
  a parametry adresy (`crate::webenv`): `WOW_HOST` je klíč `host`, `HD_ASSETS` je `hd_assets`.
- **Uložený stav.** `Config.wtf`, uložené proměnné rozhraní a addonů (i `HeroDefense.lua`) a malé
  mezipaměti klienta jsou v `localStorage` prohlížeče pod klíči `benilla:<cesta>`
  (`local_state::web_store`). Stránka se neukončuje, jen zavře, proto se na ní ukládá průběžně:
  `Config.wtf` 2 s po změně nastavení, proměnné addonů ve světě každých 30 s. Záznamy do `Logs\`
  v prohlížeči nevznikají.
- **Výchozí nastavení.** Nový hráč dostane `Config.wtf` ze stránky (`hd_config` ve
  `web/index.html`, stejný obsah jako `tools/balicek/vychozi_Config.wtf` v modulu serveru). Bez
  jména realmu by klient po prvním přihlášení ukázal výběr realmu WoW místo výběru hrdiny.
- **Shadery.** Chrome kontroluje WGSL přísněji než překladač, který klient používá na Windows:
  vzorkování textury nesmí být uvnitř podmínky závislé na datech. Jediný neplatný shader přitom
  zahodí celý snímek a obrazovka zůstane černá. `static_gx.wgsl` proto vzorkuje vždy a vybírá až
  potom (stejně jako wenilla); soubor je společný i pro Windows.
- **Překlad shaderů mimo snímek.** Každá kombinace shaderu a nastavení kreslení (pipeline) se
  musí před prvním použitím přeložit. wgpu ji v prohlížeči vytváří voláním
  `createRenderPipeline`, které odpoví hned, ale Chrome ji překládá v pořadí ostatních příkazů
  grafiky: snímek, který ji poprvé použije, se ukáže až po překladu. Hra se tak zasekla na 55 až
  178 ms pokaždé, když se objevilo něco, co se kreslí jinak než všechno dosud (nový druh
  nepřítele, kouzlo, průhledný model). Stránka (`web/index.html`, `window.__benilla_pipeline`)
  proto `createRenderPipeline` obaluje: první volání klienta překlad jen spustí přes
  `createRenderPipelineAsync`, který běží vedle, a druhé si hotovou pipeline vyzvedne. Mezi tím
  je pipeline ve stavu „vytváří se“ a klient věci, které ji potřebují, nekreslí; objeví se
  o pár snímků později, stejně jako na Windows. Klientova část je záplata v
  `third_party/bevy_render` (`pipeline_cache.rs`, popis v `BENILLA.md` vedle). Předehřátí při
  načítání (`pipe_warm`) díky tomu stihne ukázat všech 3320 variant; dřív ho po 10 s ukončil
  časový limit dřív, než se na všechny dostalo.
- **Ukazatel snímků a odezvy** je vpravo dole pod panely hry (`#mereni` ve `web/index.html`):
  `168 fps · 42 ms`. Snímky za sekundu počítá stránka sama z `requestAnimationFrame`, takže
  ukazuje to, co hráč vidí, i když klient stojí. Odezva je čas posledního pingu na herní server
  a zpět, který klient posílá jednou za 30 s (`ui_net.rs`, `window.__benilla_ping_ms`); v menu
  není, tam spojení se světem neběží. Po snímku delším než 100 ms k tomu na 6 s přibude
  `zásek 167 ms`. Kliknutí ukazatelem prochází. `?mereni=0` v adrese ho schová.
- **Čas.** `std::time::Instant` v prohlížeči spadne, všude je `web_time::Instant` (na Windows je
  to tentýž typ).
- **Velikost okna.** Plátno klienta vyplní celou stránku a mění se s oknem prohlížeče. To je
  skoro vždy širší než 16:9, protože lišty prohlížeče uberou výšku: na monitoru 1920×1080 zbude
  asi 1917×915. Každá obrazovka přes celé okno se proto zkouší i v takovém okně a se změnou
  velikosti za běhu (`--velikost` v `web/zkouska.mjs`). Rozhraní ve hře se přizpůsobuje samo.
  - **Načítací obrazovka Hero Defense** (`hero_defense/loading.rs`, funkce `place`): do okna se
    vždy vejde celá výška obrázku a jeho střední část s postavami, jmenovkami a ukazatelem
    průběhu (`SAFE_X`). V okně 4:3 až 16:9 tak obrázek vyplní okno a oříznou se jen kraje krajiny;
    v širším nebo vyšším okně se zmenší a zbytek vyplní jeho rozmazaná ztmavená kopie (zmenšenina
    192 px, kterou klient rozmaže při startu). Výplň ukazatele se počítá ze stejného měřítka.
    Do changelogu 35 obrázek okno vyplnil vždy a v okně prohlížeče mu chyběla hlava rytíře
    a ukazatel.
  - **Menu** drží panely v poměru nejvýš 16:9 jako původní WoW. To ale pruhy po stranách počítá
    jen při spuštění, takže po roztažení okna nebo přepnutí na celou obrazovku menu nesedělo
    a panely se překrývaly. Menu Hero Defense (`glue/HeroDefenseGlue/HdCommon.lua` v modulu
    serveru) pruhy přepočítává při každé změně velikosti a pozadí výběru hrdiny přes ně
    roztahuje. Přihlašovací obrazovka a tvorba hrdiny mají pruhy černé.
- **Co v prohlížeči neběží:** schránka a zápis souborů na disk (`FrameXML.log`, snímky obrazovky).
  Okno je vždy v režimu okna, velikost určuje stránka. Tlačítko „LAN hra“ v menu na stránce nic
  nezmění: adresu herního serveru určuje server stránky.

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
| 2 | Hra ve světě: síť přes WebSocket, modely, addon Hero Defense, zvuk, ukládání nastavení | hotovo 4. 12. 2026 |
| 3 | Server pro kamarády s přihlášením | hotovo 4. 12. 2026, z jiného počítače nevyzkoušeno |
| 4 | Načítání přes internet, opakovaná spuštění, výkon při vlnách, příprava na hosting | hotovo 4. 12. 2026, z jiného počítače a na hostingu nevyzkoušeno |

### Fáze 1 (4. 12. 2026)

Ověřeno skrytým Chromem (WebGPU na grafické kartě NVIDIA) proti `benilla-web-host` na tomto
počítači: přihlašovací obrazovka Hero Defense se vykreslí stejně jako v `benilla.exe` (pozadí,
logo, pole, menu vpravo dole), jde do ní psát a klikat (Nastavení otevře okno voleb). Od otevření
stránky to trvá asi 6 sekund, z toho katalogy DBC 3 sekundy. Kromě samotného klienta se stáhne
asi 38 MB dat; server je označuje jako neměnná, takže je prohlížeč příště vezme ze své mezipaměti.

Síť, zvuk, addon ve hře a ukládání nastavení zůstaly na fázi 2. Volné soubory instalace
(`eula.html`, `tos.html` a další v `Data\enUS`) server nevydává; menu Hero Defense je nepotřebuje.

### Fáze 2 (4. 12. 2026)

Ověřeno skrytým Chromem (WebGPU, NVIDIA) proti `benilla-web-host` a hernímu serveru na tomto
počítači, účet `hdtest`:

- **Přihlášení a vstup do světa.** Přihlášení přes WebSocket, seznam realmů, výběr hrdiny s menu
  Hero Defense, vstup do světa. Načítací obrazovka trvá 15 až 22 s (vývojové sestavení).
- **Ovládání.** Chůze klávesou, psaní do chatu a příkazy `/run`, klikání myší na rozhraní i do
  světa.
- **Hra.** Lobby, Připojit se a Start hry, karty výběru rasy, stavba jednotek kliknutím na
  tlačítko a do arény (goldy ubyly, jednotky stojí), vlna nepřátel s ukazateli životů a čísly
  poškození, konec hry s tabulkou výsledků.
- **Zvuk.** Hudba zóny, zvuky prostředí a zvuk addonu při startu hry (`state: running`, `peak`
  nad nulou). Poslechem ověřeno není, zkouška běží bez reproduktorů.
- **Uložení.** `Config.wtf` a uložené proměnné (i `HeroDefense.lua`) se zapisují do
  `localStorage`. Při dalším otevření stránky klient nastavení i proměnné rozhraní načetl; zpětné
  načtení `HeroDefense.lua` jde stejnou cestou, zvlášť ověřené není.
- **Skrytá záložka.** Účet bez práv GM, záložka 75 s skrytá. Bez udržování spojení server hráče
  po 52 s odpojil a klient se vrátil na přihlašovací obrazovku; s ním spojení vydrželo a hra po
  návratu pokračovala.
- **Nový hráč.** S prázdným profilem prohlížeče klient po přihlášení neukáže výběr realmu WoW
  (výchozí nastavení ze stránky) a vejde do světa. Do vstupu do světa u hradu se stáhne celkem 333 MB, z toho
  190 MB je klient ve vývojovém sestavení; načítací obrazovka 18 s. Při dalším otevření stránky
  už jsou data hry v mezipaměti prohlížeče a stahuje se hlavně klient (206 MB).

Klient pro Windows z této větve (společné jsou změny sítě, shaderu a čekání na data účtu):
`cargo check --workspace --tests` prochází, testy protokolu a sítě procházejí a skrytý běh
`benilla.exe` prošel přihlášením, vstupem do světa, startem hry a první vlnou bez chyb v logu.
Z 529 spuštěných testů `benilla-app` (síť, nastavení, uložený stav) selhávají 4 v `cvars`
a `camera_zoom`: hlídají výchozí hodnoty původní hry, které Hero Defense změnilo už dřív (uložené
heslo, dosah kamery), ne kvůli této fázi.

Co zůstává:

- **Načítání.** Každý soubor je jeden dotaz a stránka při něm stojí. První vstup do světa u hradu
  stáhne asi 4 500 souborů; z tohoto počítače to nevadí, přes internet by to trvalo mnohonásobně
  déle. Wenilla to řeší seznamem souborů, které stránka stáhne předem na pozadí
  (`web/boot.js`, `boot-manifest.json`), a dekódováním hudby mimo hlavní vlákno
  (`sound/web_load.rs`); obojí je práce fáze 4. Server také u seznamu jmen hlásí
  `complete: false`, takže se klient na každý chybějící soubor ptá zvlášť (404 v logu).
- **Zvuk při načítání** vypadává, protože hlavní vlákno čte soubory (pro načítací obrazovku
  vstupu do světa opraveno 8. 12. 2026, odstavec Zvuk výše). Ve skryté záložce hudba po chvíli
  ztichne.
- **Dlouho skrytá záložka.** Po návratu klient zpracuje vše, co mezitím ze serveru přišlo;
  po minutách v běžící hře to může chvíli trvat. Delší skrytí než 75 s vyzkoušené není.
- **Nevyzkoušeno:** víc hráčů najednou, delší hra než první vlna, obchod, kořist a talenty
  v prohlížeči, jiný prohlížeč než Chrome, běžné viditelné okno, jiný počítač.
- **Varování v logu, která hře nevadí:** `pipeline warm: TIMED OUT`, `FrameXML.log` nejde zapsat,
  `browser collider build exceeded 8 ms` při načítání.

### Fáze 3 (4. 12. 2026)

Server stránky má režim pro kamarády: přihlášení herním účtem, HTTPS s vlastním certifikátem
a přístup jen z domácích sítí a z Radmin VPN. Návod je v části Server pro kamarády. Přihlášení
z adresy (`dev_query_creds`) funguje už jen u serveru bez přihlášení.

Všechno je ověřené jen na počítači, kde server běží (adresa `127.0.0.1` a jméno `hd.test`, které
na ni vede), proti skutečnému přihlašovacímu a hernímu serveru:

- **Bez přihlášení** server vydá jen přihlašovací stránku a `/api/session`; klient, skript, data
  hry, soubory Hero Defense i `/ws` odpoví 401. Špatné heslo a neznámý účet dostanou stejnou
  odpověď. Po přihlášení vše odpovídá, po odhlášení zase ne.
- **Jako nový kamarád** (skrytý Chrome, prázdný profil): varování o certifikátu, po jeho
  potvrzení je stránka zabezpečený kontext s WebGPU. Přihlášení formulářem, klient se do hry
  přihlásí sám, výběr hrdiny, vstup do světa. Cookie sezení stránka nevidí a jméno s heslem po
  startu klienta ze stránky zmizí.
- **Celá hra přes server pro kamarády:** lobby, Start hry, karty rasy, stavba jednotky kliknutím
  a první vlna.
- **Zamykání:** po špatných heslech formulář hlásí čekání a správné heslo během něj neprojde
  (tehdy po pátém pokusu 30 s; pravidlo je od 8. 12. 2026 jiné, viz Pravidla serveru, a ověřené
  je zkouškami serveru a místně voláním `/api/login`).
- **Kolik se stahuje** (hráčské sestavení, klient po síti 19 MB):

  | Kdo | Do vstupu do světa | Další spuštění |
  |---|---|---|
  | kamarád, který jen potvrdil varování (hrdina v zóně Areny) | 229 MB | 229 MB |
  | prohlížeč, který certifikátu věří (hrdina u hradu) | 169 MB | 24 až 26 MB |

  Před zabalením klienta stahoval kamarád z prvního řádku 392 MB při každém spuštění.
- **Pomalejší síť** (stahování omezené na 20 Mbit/s a 30 ms na každý dotaz, nový kamarád, hrdina
  u hradu): klient se stáhl za 10 s a stránka přitom ukazovala procenta, výběr hrdiny byl vidět
  po minutě a půl, vstup do světa po dvou minutách a načítací obrazovka zmizela 5 minut 45 sekund
  od otevření stránky. Stáhlo se 197 MB.
- **Na tomto počítači** (vývojové sestavení, `http://127.0.0.1:8090/`): nový profil stáhne do
  světa 166 MB a další spuštění 23 MB; před zabalením klienta to bylo 333 a 206 MB.
- **Zkoušky serveru:** `cargo test -p benilla-web-host`, 44 zkoušek (přihlášení, zamykání,
  sezení, kontrola původu, certifikát, povolené sítě, přesměrování z HTTP, zabalené soubory).

Co zůstává:

- **Z jiného počítače to vyzkoušené není.** Server zatím neposlouchal jinde než na `127.0.0.1`,
  takže chybí zkouška přes domácí síť a Radmin VPN, pravidlo brány firewall a Edge. Instalace
  certifikátu do úložiště Windows vyzkoušená také není, jen její účinek.
- **Bez důvěryhodného certifikátu se stahuje pokaždé všechno** (viz tabulka). Nabízí se držet
  data v úložišti stránky místo v mezipaměti prohlížeče; vyzkoušené to není a patří to k načítání
  ve fázi 4. *Vyřešeno ve fázi 4 (zásoba souborů).*
- **Vlastní soubory Hero Defense** (`/hd`: model hradu 7 MB, obrázky menu a addonu) se stahují
  při každém spuštění i s mezipamětí. Server u nich chce pokaždé ověření a neposílá údaj, podle
  kterého by prohlížeč poznal, že se soubor nezměnil. Tvoří skoro celých 24 MB z dalšího spuštění.
  *Vyřešeno ve fázi 4: jsou v zásobě a stahují se jen po změně.*
- **Herní server vidí všechny hráče z prohlížeče pod adresou serveru stránky**, ne pod jejich
  vlastní. Týká se to záznamu adres u účtů a zákazů podle adresy.
- **Sezení jsou jen v paměti:** restart serveru stránky hráče odhlásí a rozehranou hru přeruší.

### Fáze 4 (4. 12. 2026)

Tři věci: načítání přes internet, opakovaná spuštění a výkon při vlnách. K tomu příprava na
hosting (část Na hostingu).

**Načítání.** Klient dřív četl každý soubor hry zvlášť: do vstupu do světa asi 4 600 dotazů, na
pomalejší síti skoro šest minut. Teď stránka před startem klienta stáhne všechny potřebné soubory
jedním zabaleným proudem do zásoby v prohlížeči a klient čte z ní (jak, je v části Jak to
funguje). Do úložiště jde i klient sám. Změřeno skrytým Chromem proti serveru pro kamarády na
tomto počítači, hráčské sestavení, hrdina u hradu:

| | Dřív | Teď |
|---|---|---|
| nový hráč, 20 Mbit/s a 30 ms na dotaz: do hry | 5 min 45 s | 1 min 29 s |
| totéž, staženo | 197 MB | 187 MB, z toho 48 MB až za hry |
| další spuštění, kamarád s potvrzeným varováním: staženo | 229 MB | 0,1 MB |
| další spuštění, 20 Mbit/s: do hry | jako poprvé | 28 s |
| dotazů na jednotlivé soubory do vstupu do světa | asi 4 600 | 0 |

Na tomto počítači bez omezení sítě je nový profil ve světě za 10 s a načítací obrazovka zmizí
za 24 s.

- V zásobě je 3 815 souborů před startem (265 MB, po síti 120 MB) a 1 568 na pozadí (96 MB).
  Seznam vznikl z výběru hrdiny, vstupu do světa, dvou her přes všech 30 vln a ze zátěžové
  zkoušky se všemi 36 řadami jednotek.
- Co v seznamu chybí, přečte klient po staru, jeden soubor na dotaz, a server si to zapíše.
  Dalším hráčům to pošle na pozadí.
- Po změně na serveru (nová verze addonu, nový model) stáhne prohlížeč jen změněné soubory.

**Výkon při vlnách.** Měřeno zátěžovou zkouškou serveru (`DEV;stress`: 8 arén, 896 věží,
280 nepřátel, asi čtyřikrát víc než nejtěžší skutečná hra) a profilem procesoru z Chromu
(`--cpu`). Klient má v prohlížeči jedno vlákno a to bylo při zátěži plně vytížené. Čtvrtinu jeho
času brala příprava materiálů: efekty kouzel s animovaným odstínem přepisovaly svůj materiál
každý snímek (asi 300 materiálů na snímek), vykreslování je pokaždé připravilo znovu a při každé
přípravě se prohlížeče ptalo jménem na každou funkci grafické karty. Tři úpravy:

- Odstín efektu jde přes sdílenou tabulku animací materiálů, stejně jako animovaná barva modelů,
  a materiál se nepřepisuje (`tick_fx_tint` v `entities/spell_fx/mod.rs`). Efekt, jehož materiál
  tabulku nemá, se zapíše jen tehdy, když se barva opravdu změnila.
- Odstín modelů, které vypouštějí částice, se zapisuje jen při změně (`particles/model.rs`).
- `RenderDevice` si funkce a limity grafické karty pamatuje, místo aby se na ně pokaždé ptal
  prohlížeče (čtvrtá úprava ve `third_party/bevy_render`, popis v `BENILLA.md`).

Zátěžová zkouška na hráčském sestavení, staré a nové hned po sobě:

| | Dřív | Teď |
|---|---|---|
| příprava materiálů, podíl času hlavního vlákna | 25 % | 2,6 % |
| z toho dotazy na funkce grafické karty | 13 % | 0 % |
| jeden snímek (medián) | 111 ms | 83 ms |
| snímků za sekundu | 8,7 | 12,1 |

Počítač: Ryzen 7 9800X3D a GeForce RTX 4060 Ti. Při tomto měření na něm běžela jiná hra, která
brala většinu grafické karty a pět jader, takže snímků je méně, než by bylo na volném počítači,
a čísla kolísají: první běh starého sestavení, rušený ještě překladem, dal 6,4 snímku. Na
volném počítači dělalo staré sestavení 12,8 snímku (medián 78 ms); nové na volném změřené není.
Spolehlivé jsou podíly z profilu, v obou bězích starého sestavení stejné.

Běžná hra jednoho hráče (vlny 15 a 25 se dvěma jednotkami) procesor nevytíží: hlavní vlákno je
z poloviny nečinné ve starém i v novém sestavení. Snímků bylo v obou 27 až 30 za sekundu, a to
kvůli grafické kartě sdílené s druhou hrou; na volném počítači dělá hrdina u hradu 170 snímků
za sekundu. Barvy efektů jsou po úpravě stejné: srovnávací snímky čtyř aur na hrdinovi ze
starého a z nového sestavení se neliší.

**Hosting.** Server stránky umí certifikát dodaný zvenku (`--tls-cert`, `--tls-key`). Spouštěč
pro kamarády bere certifikát, port a seznam povolených adres z `nastaveni.bat` a složku stavu jde
dát i serveru bez přihlášení. Postup je v části Na hostingu.

**Zkoušky:** `cargo test -p benilla-web-host`, 53 zkoušek. Přibyla zásoba (jména souborů, seznam,
proud i se zabalením, učení, značky archivů) a certifikát dodaný zvenku. Nová animace odstínu
efektů má tři zkoušky v `benilla-app` (`cargo test -p benilla-app --lib tint_clone`).

Co zůstává:

- **Z jiného počítače a na hostingu to vyzkoušené není**, stejně jako po fázi 3: server zatím
  neposlouchal jinde než na `127.0.0.1`. Certifikát dodaný zvenku je vyzkoušený jen tady
  a s certifikátem vydaným pro zkoušku: server se soubory PEM nastartoval, přes HTTPS vydal
  přihlašovací stránku a klienta i data bez přihlášení odmítl. Se skutečným certifikátem od
  Let's Encrypt vyzkoušený není.
- **Edge a jiné grafické karty** vyzkoušené nejsou; všechna měření jsou z Chromu na kartě NVIDIA.
- **Zásoba zabere v prohlížeči asi 1,4 GB** (soubory hry 1,2 GB, klient 220 MB). Prohlížeč ji smí
  smazat, když na disku dochází místo; hráč pak stáhne všechno znovu.
- **Seznam zásoby je potřeba udržovat.** Nové jednotky a mapy znamenají nové soubory: po změně
  hry s novým vzhledem znovu zmenšit klienta a pustit `tools/klient/zasoba_webu.js` z modulu. Co
  v seznamu přesto chybí (vzhled hrdiny, zvuk kouzla, které rozbor nenašel), naučí se server
  sám, ale až poté, co to první hráč stáhl po jednom a hra se mu přitom zadrhla; do seznamu to
  přenese `web/zasoba_pridej.sh` nebo `zasoba_webu.js --nauceno`.
- **Velká bitva zůstává těžká.** Zátěžová zkouška, čtyřnásobek nejtěžší skutečné hry, běží i na
  rychlém procesoru na 12 snímků za sekundu. Klient v prohlížeči má jedno vlákno, klient pro
  Windows jich používá víc. Zbylý čas je rozložený rovnoměrně mezi částice, vykreslování,
  animace, přepočet poloh a rušení dohraných efektů; žádná z těch věcí nebere víc než 7 %, takže
  další zrychlení už není jedna oprava. Hra osmi hráčů s plnými arénami změřená není a výkon
  nového sestavení na volném počítači taky ne.

### Záseky ve hře (7. 12. 2026, changelog 36)

Hra v prohlížeči se občas zasekla, i když herní server nebyl vytížený: na začátku vlny, při
přesunu mezi hradem a arénou a při rychlém otočení. Měřeno místní hrou ve skrytém Chrome
(okno 1917×915, devět vln po 12 s, otáčení, dva přesuny, 160 s měření, `web/zkouska.mjs
--zaseky 84,244`).

| Běh | Snímků nad 50 ms | Nejdelší | Dohromady |
|---|---|---|---|
| sestavení z changelogu 35 | 8 | 167 ms | 0,8 s |
| nové sestavení, opravy vypnuté (`?shadery=0&cteni=0`), bez uložených shaderů | 7 | 178 ms | 0,7 s |
| nové sestavení | 0 | – | 0 |
| nové sestavení, bez uložených shaderů (hráč hraje poprvé), dva běhy | 0 a 0 | – | 0 |
| nové sestavení na hostingu přes internet (odezva 44 až 75 ms), dva běhy | 0 a 0 | – | 0 |

Ve třech bězích (dva z nich jsou v tabulce) byl navíc jeden snímek dlouhý 89, 200 a 317 ms
přesně ve chvíli, kdy zkouška pořizovala snímek obrazovky. Způsobilo ho focení (Na co si dát
pozor v části Jak zkoušet bez okna), do tabulky se nepočítá a `--zaseky` ho od té doby vyřazuje
samo.

Příčiny byly tři:

1. **Překlad shaderů uvnitř snímku** (pět z osmi záseků, 55 až 167 ms). Stránka při nich skoro
   nepracovala (14 až 22 ms), čekala na Chrome. Oprava: překlad mimo snímek (Jak to funguje).
2. **Čtení modelů uvnitř snímku** (tři z osmi, 56 až 89 ms): první výskyt nového modelu četl
   soubory ze zásoby synchronně, v součtu všech záseků 160 ms čtení.
   Oprava: čtení přes `AssetServer` čeká na stránku a snímek běží dál.
3. **Soubory mimo zásobu** (jen přes internet, místní měření je nevidí). Seznam zásoby vynechával
   textury postav a celé složky ras, ze kterých v něm nic nebylo. Chyběly tak modely šesti ras,
   které hra používá pro nepřátele (kostlivec, lesní a ledový troll, taunka, naga, fel ork),
   celý draenei a textury vzhledu hrdinů všech ras. Klient je četl ze serveru po jednom, když se
   takový nepřítel nebo hrdina poprvé ukázal. Oprava: `tools/klient/zasoba_webu.js` v modulu
   bere složku `Character` celou; do seznamu tím přibylo 10 437 souborů (297 MB na disku, po
   síti 154 MB na pozadí).

Co zůstává:

- **První přehrání zvuku čte soubor uvnitř snímku** (`SoundKits::sfx`), stejně jako dalších asi
  60 míst, která čtou synchronně. Ze zásoby je to pár milisekund a v měřených hrách to zásek
  nad 50 ms neudělalo. Dlouhé čtení (89 až 317 ms) se ukázalo jen při focení zkoušky; soubor mimo
  zásobu by ale znamenal dotaz na server a zásek podle odezvy.
- **Asi deset variant shaderů se pořád překládá až ve hře** (`pipeline compiled LIVE` v logu):
  předehřátí je nezná. Čekáním na prohlížeč už hru nezaseknou, jen se věc ukáže o pár snímků
  později. Složení shaderu pro novou variantu (`naga_oil`, 30 až 40 ms práce) ale zůstává uvnitř
  snímku; na zatíženém počítači z toho byl snímek 56 ms.
- **Předehřátí končí časovým limitem 10 s** jako dřív, teď s asi 280 pipeline rozpracovanými;
  doběhnou na pozadí. Svět je vidět v 17. sekundě od otevření stránky, ve starém sestavení
  v 19.
- Měřeno jen ve skrytém Chrome na jednom počítači (karta NVIDIA), místně a proti hostingu. Edge,
  jiné karty a hra více hráčů změřené nejsou.
- Měření ruší jiná zátěž grafické karty. Když na stejném počítači běžela hra, klesl průměr ze
  114 až 119 na 74 až 89 snímků za sekundu a přibyly dva až šest snímků dlouhých 50 až 61 ms;
  příčinu od záseku klienta odliší výpis (práce rozložená do mnoha funkcí, žádná jedna dlouhá).

### Propady snímků za boje (8. 12. 2026, changelog 39)

Po opravě záseků hra běžela plynule, ale ukazatel v rohu při boji padal až na 40 snímků za
sekundu: při běhání kolem vlny a rozhlížení. Jednotlivé snímky při tom byly krátké (pod 50 ms),
takže je měření záseků nevidělo. Zkouška proto dostala scénář s pohybem (`web/zkousky/hra.mjs
--boj`, [WEB_ZKOUSKA.md](WEB_ZKOUSKA.md), Boj s pohybem) a `--zaseky` počítá i půlsekundy pod
60 % mediánu a porovnává čas funkcí na snímek v propadech s celým měřením.

Příčiny byly dvě:

1. **Ukazatele života přepisovaly sítě rozhraní.** Rozhraní se kreslí po dávkách: po sobě jdoucí
   obdélníky se stejnou texturou jsou jedna síť, jedna entita a jedno kreslení; rozhraní hry jich
   má kolem 1 650. `hero_defense/bars.rs` kreslil každý ukazatel zvlášť (plocha, ikona, hodiny,
   písmo), textury se střídaly a každá jednotka tak přidala 5 až 10 dávek. Hloubka dávky se
   počítala z jejího pořadí a z počtu všech dávek, takže kdykoli ukazatel přibyl nebo zmizel
   z pohledu, změnila se hloubka všem a `ui_pass::rebuild_ui_mesh` přepsal všechny sítě. Oprava:
   ukazatele se skládají ve čtyřech vrstvách přes všechny jednotky najednou (plochy, ikony
   seřazené podle textury, hodiny, písmo); změna hloubky je jen zápis polohy dávky, síť se
   nepřepisuje; dávky se stálým obsahem dostávají místa v zásobě sítí první, takže je dávky
   ukazatelů neposouvají. Za boje se teď přepíše pár sítí na snímek (v průměru 4 až 7).
2. **Řada dlaždic terénu se uvolňovala a načítala znovu.** Klient drží terén v okně ±26 chunků
   kolem hrdiny a dlaždici uvolňoval, když z okna vyjela o jediný chunk (33 yd). Hrad stojí 20 yd
   od místa, kde se okno posouvá o řadu dlaždic, takže hrdina, který za boje přeběhl 50 yd tam
   a zpět, pokaždé řadu pěti dlaždic uvolnil a načetl. V prohlížeči se při načtení staví kolize
   dlaždice na hlavním vlákně, 26 až 37 ms za každou (`browser collider build exceeded 8 ms`).
   Oprava: v prohlížeči se dlaždice uvolní až osm chunků za oknem (`KEEP_BAND_CHUNKS`
   v `terrain_stream/window.rs`; klient pro Windows zůstává na jednom). Znovunačtení uvolněné
   dlaždice klient zapíše (`terrain: tile (x, y) reloads after its release`).

Měření (skrytý Chrome, místní hra, okno 1917×915, karta nevytížená ničím jiným; staré sestavení
je to z changelogu 36 s opravou zvuku):

| Scénář | Staré | Nové |
|---|---|---|
| `--boj`: medián / nejnižší půlsekunda / propady | 121 / 63 / 10 z 309 | 142 / 83 / 2 z 310 |
| `--boj`: práce na snímek celkově a v propadech | 8,1 a 14,6 ms | 6,9 a 11,9 ms |
| `--boj --daleko`: medián / nejnižší / propady | 109 / 48 / 13 z 309 | 106 / 66 / 0 z 310 |
| `--boj --daleko`: stavby kolize terénu v měřeném úseku | 7 | 0 |
| `DEV;stress` (896 věží, 280 nepřátel): snímků za sekundu, medián snímku | 17,5, 55,6 ms | 19,7, 50,0 ms |

Řádek `--boj` u nového sestavení je měřený na sestavení jen s úpravou rozhraní (bez úpravy
terénu, která se v tomto scénáři neprojeví).

Co zůstává:

- **Skutečná hra v okně není změřená.** Hlášených 34 snímků za sekundu (vlna 5, 18 nepřátel,
  otevřená okna Poškození a Statistiky) se ve zkoušce napodobit nepovedlo; skrytý Chrome kreslí
  bez omezení obnovovací frekvencí a zkouška má lehčí scénu.
- **Změna stálé části rozhraní pořád přepíše 850 až 1 550 sítí najednou** (při boji zhruba jednou
  za sekundu). `?ui_mesh_stat=1` v adrese vypisuje každých 5 s, kolik sítí se přepsalo.
- **V propadech, které zbyly, přibývá čas ve skriptech rozhraní** (Lua při událostech hry,
  rozložení oken) a ve skládání rozhraní (`paint_extract`).
- **Širší pás terénu drží v paměti až o řadu dlaždic víc** na každé straně; kolik paměti to
  stojí, změřené není.

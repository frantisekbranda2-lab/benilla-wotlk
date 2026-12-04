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

`tools/` je v `.gitignore`. Kontrola překladu (z Git Bash):

```
WASI_SDK="$(pwd -W)/tools/wasi-sdk" cargo check --target wasm32-unknown-unknown -p benilla-app --no-default-features
```

## Průzkum (4. 12. 2026)

- Bevy 0.18.1 a wgpu 27 jsou stejné jako ve wenille. Ze 46 souborů, které wenilla kvůli
  prohlížeči upravila, jich 36 existuje i tady na stejném místě.
- Na `wasm32` se vynechá schránka (`arboard`), alokátor `mimalloc` a zvukové zařízení přes `cpal`
  bez Web Audio. `getrandom` bere náhodu z prohlížeče (`js`), SRP6 přihlášení ji potřebuje.
- Lua 5.1 zůstává v C: `third_party/lua-src` ji pro `wasm32-unknown-unknown` přeloží překladačem
  z wasi-sdk (`$WASI_SDK`) s LLVM SJLJ místo `longjmp`. `third_party/mlua-sys` je kopie
  z wenilly: `lua_Integer` zůstává 64bitový i na `wasm32` (`third_party/mlua-sys/BENILLA.md`).
  Benilla pro 1.12 mezitím Lua přepsala do Rustu (`benilla-lua`); tady zatím ne.
- Po těchto úpravách se přeloží všechny knihovny a v `benilla-app` zbývá 16 chyb: zvuk
  streamovaný ze souboru (kira ho na `wasm32` nemá), schránka, místní čas a míchání
  `std::time::Instant` s `bevy::platform::time::Instant`.
- Hlavní práce je za běhu, ne v překladu: v prohlížeči nejsou vlákna, přímé TCP, soubory ani
  `std::time::Instant` (spadne). Míst, která je používají, je tu podobně jako ve wenille.

## Fáze

| Fáze | Co | Stav |
|---|---|---|
| 1 | Přihlašovací obrazovka v prohlížeči: překlad do wasm, data přes HTTP, hodiny, plátno, server pro zkoušky | probíhá |
| 2 | Hra ve světě: síť přes WebSocket, modely, menu a addon Hero Defense, zvuk, ukládání nastavení | |
| 3 | Server pro kamarády s přihlášením | |
| 4 | Výkon při vlnách | |

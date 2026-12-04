#!/usr/bin/env bash
# Prenese do seznamu zasoby (web/zasoba.txt) soubory, ktere se server stranky naucil: ty, na ktere
# se klienti ptali jednotlive, protoze je v zasobe nemeli.
#   web/zasoba_pridej.sh <slozka --state serveru | soubor hd-web-nauceno.txt> [pred|pozadi]
# Druhy parametr rika, kam nove soubory patri: `pred` (vychozi) je klient stahne jeste pred startem,
# `pozadi` az za behu hry. Co uz v seznamu je, zustava, kde bylo. Seznam je serazeny, aby se v gitu
# dobre porovnaval; po zmene je potreba ho dostat do slozky stranky (web/build.sh, nebo ho tam
# zkopirovat) a pustit server stranky znovu.
set -euo pipefail
cd "$(dirname "$0")/.."
ZDROJ="${1:?chybi slozka --state serveru nebo soubor hd-web-nauceno.txt}"
KAM="${2:-pred}"
case "$KAM" in
  pred|pozadi) ;;
  *) echo "druhy parametr je pred, nebo pozadi"; exit 1 ;;
esac
[ -d "$ZDROJ" ] && ZDROJ="$ZDROJ/hd-web-nauceno.txt"
[ -f "$ZDROJ" ] || { echo "$ZDROJ neni soubor"; exit 1; }
SEZNAM=web/zasoba.txt
[ -f "$SEZNAM" ] || : > "$SEZNAM"
export LC_ALL=C
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# Dosavadni seznam: nad carou `---` pred startem, pod ni na pozadi.
tr -d '\r' < "$SEZNAM" | awk '$0 == "---" { exit } $0 !~ /^#/ && NF' | sort -u > "$TMP/pred"
tr -d '\r' < "$SEZNAM" | awk 'pod && $0 != "---" && $0 !~ /^#/ && NF; $0 == "---" { pod = 1 }' \
  | sort -u | comm -23 - "$TMP/pred" > "$TMP/pozadi"
# Naucene: jen klice souboru, jak je bere server (mala pismena, ASCII, bez sluzeb `/data/__...`).
tr -d '\r' < "$ZDROJ" | { grep -E '^/(data|hd)/[ -~]+$' || true; } \
  | { grep -v -e '[A-Z\]' -e '^/data/__' || true; } | sort -u > "$TMP/nauceno"
sort -u "$TMP/pred" "$TMP/pozadi" > "$TMP/zname"
comm -23 "$TMP/nauceno" "$TMP/zname" > "$TMP/nove"
cat "$TMP/nove" >> "$TMP/$KAM"

{
  echo "# Soubory, ktere si klient v prohlizeci stahne do zasoby (crates/benilla-web-host/src/zasoba.rs)."
  echo "# Nad carou --- ty, ktere chce pred startem; pod ni ty, ktere se stahnou az za behu hry."
  echo "# Jsou tu jen jmena: co z nich na serveru neni, pozna server sam. Seznam doplnuje"
  echo "# web/zasoba_pridej.sh z toho, co se server stranky naucil (docs/WEB_KLIENT.md)."
  sort -u "$TMP/pred"
  if [ -s "$TMP/pozadi" ]; then
    echo "---"
    sort -u "$TMP/pozadi"
  fi
} > "$SEZNAM"
echo "$SEZNAM: pridano $(wc -l < "$TMP/nove" | tr -d ' ') ($KAM), pred startem $(sort -u "$TMP/pred" | wc -l | tr -d ' '), na pozadi $(sort -u "$TMP/pozadi" | wc -l | tr -d ' ')"

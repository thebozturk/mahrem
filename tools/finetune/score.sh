#!/bin/sh
# Bir modeli bir altın dosyada karar 0025'in yöntemiyle değerlendirir.
#
#   tools/finetune/score.sh <aday | checkpoint-dizini> <altın.jsonl> <çekirdek-tahmini.jsonl> <çıktı-dizini>
#
# Çekirdeğin tahmini: `mahrem-bench predict --gold <altın.jsonl> --out ...`.
# Model bir kez 0,3 eşikle çalışır; her eşik için bir satır yazılır:
#   <eşik> <sızıntısız belge oranı, çekirdekle> <yanlış alarm oranı, model tek başına>
# Ayrıntılı raporlar `mahrem-bench score --json` olarak çıktı dizinindedir.
set -eu
model=$1 gold=$2 core=$3 out=$4
bench=${MAHREM_BENCH:-target/release/mahrem-bench}
predict="uv run -q --script tools/candidates/predict.py"
mkdir -p "$out"
HF_HUB_OFFLINE=1 $predict "$model" "$gold" "$out/model.jsonl" >&2
for t in 0.3 0.4 0.5; do
  $predict merge "$out/model.jsonl" "$core" "$out/merged-$t.jsonl" "$t" >/dev/null
  $bench score --gold "$gold" --pred "$out/merged-$t.jsonl" --json "$out/merged-$t.json" >/dev/null
  $bench score --gold "$gold" --pred "$out/model.jsonl" --min-score "$t" --json "$out/model-$t.json" >/dev/null
  echo "$t $(jq -r .leak_free_rate "$out/merged-$t.json") $(jq -r .false_alarm_rate "$out/model-$t.json")"
done

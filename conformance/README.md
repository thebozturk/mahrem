# Conformance seti

Aynı girdi Rust çekirdeği, Python paketi ve gateway üzerinden aynı çıktıyı vermelidir. Bu klasördeki dosyalar her dilin testleri tarafından okunur.

| Dosya | İçerik |
| --- | --- |
| `validators.jsonl` | Doğrulayıcılar ve Türkçe harf dönüşümü: `{"func", "input", "expected"}` |
| `analyze.jsonl` | Tanıyıcılar (yapısal, kalıba dayalı, gizli bilgi), varsayılan eşikle: `{"text", "expected": [{"label", "start", "end", "text", "source"}]}`. Konumlar code point cinsinden; skor karşılaştırılmaz |
| `session.jsonl` | Oturum: aynı oturumda sırayla maskelenen mesajlar ve geri yerleştirilen yanıt. `{"name", "turns": [{"text", "entities"?: [[start, end, label]], "masked", "replacements": [{"label", "placeholder", "start", "end", "escaped"}]}], "reply", "unmasked", "tags": [{"written", "label", "number", "form", "resolved", "start", "end"}]}`. Ek uyumunun geniş ölçümü [geri yerleştirme setindedir](../datasets/restore-v0/README.md); bu dosya API sözleşmesini sınar |
| `policy.jsonl` | Politika: eylemler, en katı eylemin kazanması, engellemenin oturumu değiştirmemesi, belirsizlik bandı, ön ayarlar, değer listeleri. `{"name", "policy": "ön ayar adı" \| {"default"?, "operator"?, "threshold"?, "uncertain_from"?, "labels"?: {etiket: eylem \| {"action"?, "operator"?, "threshold"?, "uncertain_from"?}}, "allow"?: [değer], "deny"?: {etiket: [değer]}}, "hash_key"?, "turns": [{"text", "entities"?, "masked", "replacements": [{"label", "placeholder", "start", "end", "uncertain"}], "warnings": [{"label", "start", "end", "uncertain"}]} \| {"text", "entities"?, "blocked": [{"label", "start", "end", "uncertain"}]}], "reply"?, "unmasked"?}`. Kuralda yazılmayan operatör, eylem `maskele` ise varsayılan kuralınkidir, değilse `etiket`. `hash_key` UTF-8 metindir. Politika ya da oturum kurulamıyorsa `turns` yerine `"error": true` |
| `operators.jsonl` | Operatörler: kısmi maske, anahtarlı hash, geri yerleştirilmemeleri, sonraki mesajda aynı çıktı, anahtar ve etiket hataları. Biçim `policy.jsonl`'ınkidir; `replacements` öğelerinde `"operator"` ve `"escaped"` de vardır. Hash'ler çekirdekten bağımsız olarak hesaplanmıştır: HMAC-SHA256(anahtar, `mahrem/hash/1` 0x00 etiket kimliği 0x00 karşılaştırma anahtarı), ilk 12 onaltılık hane |
| `fakes.jsonl` | Sahte veri operatörü: ad ve e-postanın sahte değeri, iki yönde ek çekimi, ad parçalarının tek başına geri gelmesi, büyük harf, hitaptan cinsiyet, girdideki sahte değerin kaçışı, yer tutucuya düşen ad, hatalar. Biçim `operators.jsonl`'ınkidir; ek olarak `"seed"` (oturumun tohumu) ve yanıtta bulunan sahte değerler `"fakes": [{"written", "label", "start", "end"}]`. Sahte değerler tohuma ve çekirdeğin ad listelerine bağlıdır: listeler değişirse beklenen çıktılar yeniden üretilir |
| `policy-files.jsonl` | Politika dosyası (YAML): ön ayarın üzerine kurulan kurallar, değer listeleri, uyarılar ve hataların konumu. `{"name", "yaml", "default": {"action", "operator", "threshold", "uncertain_from"}, "labels": {etiket: kural}, "allow": [değer], "deny": {etiket: [değer]}, "warnings": [{"line", "column"}]}`. `labels`: kuralı ayrıca belirtilen etiketler, ön ayardan ya da dosyadan. Dosya geçersizse `{"name", "yaml", "error": {"line", "column"}}`; konum yoksa `null`. İleti metni karşılaştırılmaz |

Kurallar:

- Yalnızca sentetik değerler kullanılır. Kimlik numaraları desen numaralarıdır (`11111111110` gibi), kart numaraları kart ağlarının test numaralarıdır.
- E-posta adresleri `example.com`, `.org` ya da `.net` alan adındadır; telefonlar `0555 000 00 NN` desenindedir.
- Yeni bir fonksiyon eklendiğinde hem `crates/mahrem-core/tests/conformance.rs` hem `crates/mahrem-py/tests/test_conformance.py` güncellenir. `policy-files.jsonl`'ın Rust tarafı `crates/mahrem-policy/tests/conformance.rs`'tir.

# Conformance seti

Aynı girdi Rust çekirdeği, Python paketi ve gateway üzerinden aynı çıktıyı vermelidir. Bu klasördeki dosyalar her dilin testleri tarafından okunur.

| Dosya | İçerik |
| --- | --- |
| `validators.jsonl` | Doğrulayıcılar ve Türkçe harf dönüşümü: `{"func", "input", "expected"}` |
| `analyze.jsonl` | Yapısal tanıyıcılar, varsayılan eşikle: `{"text", "expected": [{"label", "start", "end", "text", "source"}]}`. Konumlar code point cinsinden; skor karşılaştırılmaz |
| `session.jsonl` | Oturum: aynı oturumda sırayla maskelenen mesajlar ve geri yerleştirilen yanıt. `{"name", "turns": [{"text", "entities"?: [[start, end, label]], "masked", "replacements": [{"label", "placeholder", "start", "end", "escaped"}]}], "reply", "unmasked", "tags": [{"written", "label", "number", "form", "resolved", "start", "end"}]}`. Ek uyumunun geniş ölçümü [geri yerleştirme setindedir](../datasets/restore-v0/README.md); bu dosya API sözleşmesini sınar |

Kurallar:

- Yalnızca sentetik değerler kullanılır. Kimlik numaraları desen numaralarıdır (`11111111110` gibi), kart numaraları kart ağlarının test numaralarıdır.
- E-posta adresleri `example.com`, `.org` ya da `.net` alan adındadır; telefonlar `0555 000 00 NN` desenindedir.
- Yeni bir fonksiyon eklendiğinde hem `crates/mahrem-core/tests/conformance.rs` hem `crates/mahrem-py/tests/test_conformance.py` güncellenir.

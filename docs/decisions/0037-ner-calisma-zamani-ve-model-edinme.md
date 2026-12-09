# 0037: NER'in çalışma zamanı: ONNX Runtime çalışırken yüklenir, model elle edinilir

Durum: kabul edildi
Tarih: 2026-12-09

## Bağlam

[0022](0022-gliner2.5-onnx-ve-egitim-ortami.md) modelin ONNX Runtime ile çalışacağına karar verdi, ama üç konuyu açık bıraktı:
- ONNX Runtime bağlaması ve tokenizer, lisans ve tedarik zinciri açısından;
- modelin nasıl edinileceği;
- hız.

İnce ayarlı model [0036](0036-ince-ayarli-modelin-yayini.md) ile yayınlandı. Şimdi `mahrem-ner`'e alınacak.

gliner2 2.2.0'ın çıkarım yolu incelendiğinde, grafiğin dışında kalan bir kapı bulundu: çekimser kalma. Sınır başlığı her etiket için bir logit (`null_logits`) üretir. Olasılığı 0,5'i aşan etiketin bütün adayları atılır. Bu çıktı yayınlanan ilk ONNX grafiğinde yoktu.

## Karar

- **ONNX Runtime:** Bağlama `ort` 2.0.0-rc.13'tür (MIT OR Apache-2.0), `load-dynamic` özelliğiyle.
  - ONNX Runtime kütüphanesi derlemede indirilmez ve bağlanmaz; çalışırken verilen yoldan yüklenir.
  - Python'da kütüphaneyi Microsoft'un `onnxruntime` paketi (MIT) sağlar. Rust kullanıcısı yolu kendisi verir.
  - Sürüm adayı tam sürümle sabitlenir. rc.13, workspace'in Rust 1.89 sınırına uyan son sürümdür. Kararlı 2.0 çıkınca ona geçilir.
- **Tokenizer:** `tokenizers` 0.23 (Apache-2.0) kullanılır.
  - Varsayılan özellikler kapalıdır, düzenli ifade motoru `fancy-regex`'tir; C ve C++ kütüphaneleri (onig, esaxx) gelmez.
  - `tokenizer.json` modelin dizininden okunur.
- **Grafik:** ONNX grafiği dördüncü çıktı olarak `null_logits`'i verir.
  - Yeniden aktarılan grafik, açık bölümde 753/753, zor örneklerde 82/82 parçada PyTorch'la aynı span'leri ve aynı çekimser kalma kararlarını verdi.
  - Hugging Face'teki `onnx/` yeni bir commit'le güncellenir; PyTorch ağırlıkları değişmez.
- **Ön işleme ve çözme:** Rust'ta, gliner2 2.2.0'ın davranışına birebir uyacak biçimde yazılır.
  - **İstem:** `( [P] entities ( [E] ad1 [E] ad2 … ) ) [SEP_TEXT]`.
  - **Metin:**
    - Sonuna nokta eklenir.
    - Sözcükler Python'un küçük harf eşlemesiyle küçültülür (`İ` → `i̇`).
    - Sözcük bölücü elle yazılır, çünkü Python `re` ile Rust `regex` `\w`'da, `\s`'de ve `İ/ı`'nın büyük-küçük harf eşleştirmesinde ayrışıyor.
  - **Tokenizer ve indeksler:** Her öge tek başına tokenize edilir. Sözcüğün indeksi, ilk parçasının konumudur.
  - **Çözme:** Sırayla:
    1. Eşik uygulanır (≥).
    2. Çekimser kalma kapısı uygulanır (> 0,5).
    3. Her etikette örtüşmeyen ve toplam olasılığı en yüksek span kümesi seçilir.
    4. Karakter konumları hesaplanır.
  - Testler Python kütüphanesinin çıktısıyla karşılaştırır.
- **Model edinme:** Kütüphane kendiliğinden ağa çıkmaz.
  - Rust tarafı model dizininin yolunu alır.
  - Python'da isteğe bağlı `mahrem[ner]` eki, `onnxruntime` ve `huggingface_hub`'ı getirir. İndirme açıkça çağrılan bir fonksiyondur: sabit commit SHA'sıyla indirir, dosyaların SHA-256'sını denetler.
- **Uzunluk:** Grafik en çok 512 token alır. Aşan parça sözcük sınırında bölünür. Python'daki ölçümde açık bölümün 754 parçasından biri 512 token'ı aşıyordu.

## Deneme

- **Tokenizer:** Rust'taki tokenizer, aralarında `i̇n`, `[E]` ve `kimlik numarası` da olan 11 ögede Python'la aynı kimlikleri verdi.
- **ONNX Runtime:** Python paketinin ONNX Runtime kütüphanesi (1.32.0) Rust'tan yüklendi. Aynı girdilerde aday indeksleri ve geçerlilik maskesi birebir aynı çıktı. Logitlerde en büyük fark 2,2·10⁻⁴.
- **Bağımlılık denetimi:** `cargo deny check`'te advisories, bans, licenses ve sources temiz. Beş paket iki sürümle bulunuyor.
- **Betikler:** `tools/finetune/ner_fixture.py` ve `crates/mahrem-ner/tests/spike.rs`, commit `7a84233`'te. Ön işleme ve çözme yazılınca yerlerini [`tools/finetune/ner_golden.py`](../../tools/finetune/ner_golden.py) ve `crates/mahrem-ner`'in testleri aldı.

## Sonuç doğrulaması

Ön işleme ve çözme yazıldıktan sonra Rust'ın span'leri, ölçümdeki `predict.py` çıktısıyla karşılaştırıldı:
- **Açık bölüm:** 681 belgenin hepsinde aynı.
- **Zor örnekler:** 82 belgenin hepsinde aynı.
- **Skor farkı:** en çok 5·10⁻⁴; ölçüm dosyası skoru üç haneye yuvarlıyor.
- **Bölünen parça:** açık bölümde 512 token'ı aşan tek parça (`gold-v0-001012`, istemle 538 token) Rust'ta ikiye bölündü. Span'leri yine aynı, skorlarda fark en çok 1,9·10⁻².
- **Sözcük bölücü:** açık bölüm, zor örnekler, eğitim ve doğrulama kümelerinin 7.498 parçasının hepsinde Python'la aynı.
- **ONNX Runtime sürümü:** span'ler ONNX Runtime 1.23.2 ile de aynı. Python 3.10'da ve macOS Intel'de `onnxruntime` paketinin en yeni sürümü budur.

## Reddedilenler

- **`ort`'un varsayılanı `download-binaries`:** Önceden derlenmiş ikili derleme sırasında pyke'ın sunucusundan iner. `cargo-deny` bunu görmez; tedarik zincirinin bir parçası denetimin dışında kalır.
- **`tokenizers`'ın varsayılanı `onig`:** C kütüphanesidir. Derleme bir C derleyicisi ister.
- **Saf Rust bir çalışma zamanı (tract):** Denenmedi. 0022 ONNX Runtime'ı seçti; tract'ın bu grafikteki işlem kapsamı ve hızı ayrı bir deneme ister.
- **Modeli ilk kullanımda kendiliğinden indirmek:** Bir maskeleme kütüphanesinin habersiz ağa çıkması beklenmez. Kapalı ağlarda da çalışmalı.
- **Çekimser kalma kapısını atlamak:** Bugünkü verilerde sonucu çoğunlukla değiştirmez, ama referanstan sapar ve eşitlik testi anlamını yitirir.

## Sonuç

- **Sürüm adayı:** `ort`'un API'si kararlı değil. Sürüm yükseltmesi ayrı bir iştir.
- **Rust kullanıcısı:** ONNX Runtime'ı kendisi kurar.
- **Python paketi:** NER yalnızca `mahrem[ner]` ekiyle gelir; çekirdek paket büyümez.
- **Bağımlılık sayısı:** Workspace'e `tokenizers`'ın bağımlılıklarıyla 89 paket girer. `mahrem-core` bağımlılıksız kalır.
- **Hız:** Ölçümü 3. aşamaya kaldı. Python'da ONNX Runtime parça başına 202 ms, PyTorch 149 ms sürüyor.

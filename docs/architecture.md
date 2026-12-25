# Mimari

Bu belge crate sınırlarını ve bağımlılık yönünü anlatır. Ürünün ne yaptığı ve veri akışı (tespit → maske → vault → geri yerleştirme) [README.md](../README.md)'deki "How it works" bölümündedir; burada tekrar edilmez.

## Bugünkü durum

```mermaid
flowchart TD
    Py["mahrem-py<br/>PyO3 bağlaması"] --> Core["mahrem-core<br/>tanıyıcılar, doğrulayıcılar,<br/>harf dönüşümü, etiketler, konum dönüşümü,<br/>sahte değer üreticileri, oturum, ek uyumu,<br/>politika, operatörler"]
    Py --> Policy["mahrem-policy<br/>politika dosyası (YAML)"]
    Py --> Ner
    Policy --> Core
    Cli["mahrem-cli<br/>mahrem (binary)"] --> Policy
    Cli --> Core
    Dataset["mahrem-dataset<br/>altın set kayıtları, doğrulayıcı,<br/>geri yerleştirme seti koşucusu"] --> Core
    Datagen["mahrem-datagen<br/>sentetik veri (binary)"] --> Harness["mahrem-harness<br/>plan, aşama, shard, durum"]
    Datagen --> Llm["mahrem-llm<br/>OpenAI uyumlu istemci"]
    Datagen --> Dataset
    Datagen --> Core
    Bench["mahrem-bench<br/>ölçüm (binary)"] --> Dataset
    Bench --> Core
    Bench --> Ner["mahrem-ner<br/>NER (ONNX Runtime)"]
    Ner --> Core
    Conf[("conformance/<br/>ortak vakalar")] -. "okur" .- CoreTest["mahrem-core testleri"]
    Conf -. "okur" .- PyTest["mahrem-py testleri"]
```

- Kod `mahrem-core`, `mahrem-py`, `mahrem-policy`, `mahrem-cli`, `mahrem-dataset`, `mahrem-harness`, `mahrem-llm`, `mahrem-datagen`, `mahrem-bench` ve `mahrem-ner` içindedir. Diğer crate'ler yer tutucudur ve hiçbir bağımlılıkları yoktur.
- `mahrem-core`'un çalışma zamanı bağımlılıkları yalnızca RustCrypto'nun `hmac` ve `sha2` crate'leridir; anahtarlı hash operatörü için. Gerekçe: [0032](decisions/0032-operatorler.md). Etiket listesi (`Label`) burada durur, çünkü motorun çıktısı bu türlerle ifade edilir.
- Yapısal, kalıba dayalı ve gizli bilgi tanıyıcıları (`mahrem_core::detect`, `analyze`) çekirdektedir; bağımlılıksız, elle yazılmış bir tarayıcıdır. Gerekçe: [0011](decisions/0011-yapisal-tarayici.md), [0027](decisions/0027-kaliba-dayali-taniyicilar.md), [0031](decisions/0031-gizli-bilgiler.md).
- Oturum (`mahrem_core::session`, `Session`) çekirdektedir: maskeleme, yer tutucu numaralandırma, geri yerleştirme. Eşleme yalnızca bellekte durur; `mahrem-vault` gelince oraya taşınacak. Kılavuz: [masking.md](masking.md); gerekçeler: [0019](decisions/0019-etiket-bicimi-ve-numaralandirma.md), [0021](decisions/0021-bozuk-etiket-ve-kacis.md).
- Politika modeli (`mahrem_core::policy`: eylem, operatör, eşik, belirsizlik bandı) çekirdektedir ve oturum onu uygular. Operatörler (`mahrem_core::operator`: kısmi maske, anahtarlı hash) de çekirdektedir; hash anahtarını uygulama verir, çekirdek ortam değişkeni okumaz. Gerekçeler: [0028](decisions/0028-politika-eylemleri-ve-belirsizlik-bandi.md), [0032](decisions/0032-operatorler.md).
- Politika dosyasını (YAML) `mahrem-policy` okur ve çekirdeğin `Policy`'sini kurar; çekirdek dosya okumaz. Python paketi ve `mahrem-cli` bu crate'i kullanır, gateway de kullanacak. Gerekçe: [0030](decisions/0030-politika-dosyasi.md), başvuru: [policy.md](policy.md).
- `mahrem-cli` `mahrem` komutudur. Bugün yalnızca `mahrem policy check` var; PRD'deki öteki komutlar aynı ikiliye eklenecek.
- Ek uyumu (`mahrem_core::suffix`) çekirdektedir. Geri yerleştirme ve veri üretimi aynı kuralları kullanır; modül eskiden `mahrem-datagen`'deydi. Gerekçe: [0020](decisions/0020-ek-cekimi.md).
- Sahte değer üreticileri (`mahrem_core::fake`) de çekirdektedir: sentetik veri hattı ve ileride sahte veri operatörü aynı kodu kullanır. Gerekçe: [0010](decisions/0010-sahte-deger-ureticileri.md).
- `mahrem-py` çekirdeği, politika dosyası okuyucusunu ve NER'i dışarı açar; kendi mantığı yoktur. Modelin indirilmesi (`download_ner`, sabit commit ve SHA-256) paketin Python kısmındadır.
- `mahrem-dataset` motor değil, veri aracıdır: altın set ve tahmin dosyalarının kayıt tipleri, doğrulayıcısı, dağılım raporu, açık/kapalı bölmesi ve kapalı bölüm özeti ([format](gold-set/README.md), [kompozisyon](gold-set/composition.md)). Geri yerleştirme setinin ([format](../datasets/restore-v0/README.md)) vakalarını çekirdeğin oturumuyla çalıştıran koşucu da buradadır. Bench ve veri üretimi bunu kullanacak. Gerekçe: [0004](decisions/0004-veri-seti-crate.md).
- `mahrem-harness` toplu iş çalıştırıcıdır: deterministik plan, kaldığı yerden devam, köken kaydı. Hiçbir Mahrem crate'ine bağımlı değildir; LLM'i bilmez. Aşamayı yazan üst binary LLM'i çağırır. Gerekçe: [0008](decisions/0008-harness.md).
- `mahrem-llm` OpenAI uyumlu istemcidir: yeniden deneme, eşzamanlılık sınırı, token sayacı. Hiçbir Mahrem crate'ine bağımlı değildir. Varsayılan olarak yalnızca yerel uca bağlanır: [0009](decisions/0009-llm-yerel-uc.md).
- `mahrem-bench` metrikleri `mahrem-dataset`'in `eval` modülünden alır; kendisi ince bir binary'dir. Rapor yalnızca sayı içerir. Gerekçe: [0012](decisions/0012-benchmark-metrikleri.md), kılavuz: [benchmark.md](benchmark.md).
- `mahrem-ner` ince ayarlı modeli ONNX Runtime ile CPU'da çalıştırır. Bağımlılıkları `ort` (`load-dynamic`: ONNX Runtime derlemede indirilmez, çalışırken yüklenir) ve C kütüphanesiz `tokenizers`'tır; çekirdek bağımlılıksız kalır. Ön işleme ve çözme gliner2 2.2.0'a birebir yazıldı; span'ler açık bölümde ve zor örneklerde ölçümdekiyle aynı. Bulduklarını oturuma skorlu span olarak verir (`Span::with_score`); politikanın eşiği ve bandı uygulanır. `mahrem-bench predict --ner` ve Python paketi (`mahrem.Ner`, `session(ner=...)`) onu kullanır. Python'da kütüphane `onnxruntime` paketinden bulunur; model `download_ner()` ile sabit commit'ten indirilir. Gerekçe: [0037](decisions/0037-ner-calisma-zamani-ve-model-edinme.md), kılavuz: [detection.md](detection.md#ner-model).
- `mahrem-datagen` ilk üst binary'dir: harness'ın aşamasını yazar, LLM'i çağırır, değerleri çekirdeğin üreticileriyle yerleştirir, kayıtları `mahrem-dataset`'le doğrular ve böler. Kılavuz: [datagen.md](datagen.md). Etiketleme iş akışı da buradadır (`label`): adayın span'lerini tanıyıcılarla, sözlüklerle ve tahmin dosyalarıyla karşılaştırır. Kılavuz: [labeling.md](labeling.md), gerekçe: [0038](decisions/0038-etiketleme-kaynaklarin-birlestirilmesi.md).

## Değişmeyecek sınırlar

- **Tek motor.** Tespit, maskeleme ve geri yerleştirme mantığı `mahrem-core`'da yaşar. Python paketi, gateway ve benchmark bu mantığı yeniden yazmaz, çağırır.
- **Conformance bunu doğrular.** Aynı girdi her yüzeyde aynı çıktıyı vermelidir; vakalar `conformance/` altındadır.
- **`unsafe` yalnızca `mahrem-py`'de.** Workspace'in geri kalanında `unsafe_code = "forbid"`.

## Planlanan, henüz yazılmamış

Crate başlıklarında yazan niyetlerdir; kod gelince bu bölüm "Bugünkü durum"a taşınır.

- `mahrem-llm`'i ayrıca `mahrem-gateway` kullanacak.
- `mahrem-tools`'u ajanlar ve MCP sunucusu kullanacak.
- `mahrem-vault` etiket ile gerçek değer eşlemesini şifreli saklayacak.

Bir crate ilk kez doldurulurken sınırı ve bağımlılıkları burada güncellenir; gerekçesi [decisions/](decisions/README.md) altına yazılır.

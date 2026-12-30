# Durum

Bu dosya "nerede kaldık" sorusunun cevabıdır. Kısa kalır ve her iş bitiminde üzerine yazılır; geçmiş `git log`'dadır, büyük plan [ROADMAP.md](ROADMAP.md)'dedir.

Son güncelleme: 2026-12-30

## Aşama

**v0.5** (model katmanı). Çıkış kapısı: Kapı 2, sızıntısız belge en az %80 ve geri yerleştirme en az %99. **Geri yerleştirme ölçütü sağlanmadı:** bağımsız setteki tek ölçüm %95,7 (287/300) ([rapor](reports/restore-blind-v0/README.md)); geliştirme setinde %99,3. Sızıntısız belge ölçütü ince ayarlı modelle kapalı bölümde sağlandı: %90,9 ([rapor](reports/finetune-gold-v0/README.md)). Model Mahrem'in içinde çalışıyor ve 0.3.0'dan beri Python paketinde (`mahrem[ner]`).

## Son biten

- İkinci bağımsız geri yerleştirme setinin protokolü ve aracı ([karar 0040](docs/decisions/0040-bagimsiz-set-uc-yazar-ve-sayim.md), [kılavuz](docs/datagen.md#bağımsız-geri-yerleştirme-seti)):
  - Beklenen metni üç model ailesi yazar; en az ikisinin birebir aynı yazdığı metin alınır. Forma yalnızca üçünün de ayrıştığı vakalar girer.
  - Proje sahibinin karar vermediği vaka sete girmez ve ölçümde geçmemiş sayılır (`restore build --allow-undecided`).
  - Çözülmeyen yer tutucu sayısını yazarlar değil araç hesaplar; sayaç motorun tanıyıcısını çağırmaz. İlk setin 300 yanıtında hiç çözülmeyen yer tutucu bulmuyor (yazarlar 16 saymıştı).
  - Yanıtlar birkaç modele bölünebilir (`part`, `parts`). `prior` ile ilk sette kullanılmamış belgeler öne alınır, kullanılmış belgeye başka bir iş verilir.
  - Yazar istemine kılavuzun iki kuralı eklendi: numarasız ayraçlı parça yer tutucu değildir; bağlaç ve soru eki uyuma girer.
  - Set henüz üretilmedi.
- Bağlaç ve soru eki uyumu ([karar 0039](docs/decisions/0039-baglac-ve-soru-eki-uyumu.md), [kılavuz](docs/masking.md#suffixes)):
  - Değerden sonra ayrı yazılan `de`/`da` ve `mı`/`mi`/`mu`/`mü` gerçek değere göre düzelir: `<KİŞİ_1>'in de` → `Akın'ın da`. Sahte değerde de çalışır.
  - Eksiz kişi adından sonra, büyük harfli sözcükten önceki `de` değişmez (`Maria de Souza`).
  - `restore-blind-v0` düzeltmeden sonra 289/300; Kapı 2'nin sayısı ilk ölçümdür ve değişmez. `restore-v0` 535/539'da kaldı.
  - `conformance/session.jsonl`'a 6 vaka eklendi; toplam 179.
  - Yazım hatalı kurum adında iyelik eki (`Marmara Bnakası'nda`) bilinen sınır olarak kaldı.
- Kapı 2'nin geri yerleştirme ölçümü ([rapor](reports/restore-blind-v0/README.md)): mühürlü sette tek ölçüm, **287/300 (%95,7)**.
  - Metin 297 vakada (%99,0) beklenenle aynı. Yanlış olan 3 vaka: yer tutucudan sonra ayrı yazılan `de`/`da` (2) ve yazım hatalı kurum adında iyelik eki (1).
  - 10 vakada metin doğru, çözülmeyen sayısı farklı: set, LLM'in kendi yazdığı sayısız ayraçlı parçaları (`<İmza>`, `<Ad Soyad>`, tarih damgaları) yer tutucu saymış; kılavuza göre değiller. Bunların 8'i iki yazarın uyuştuğu vakalar.
  - Motorun yazarının karar verdiği 3 vaka olmadan: 286/297 (%96,3).
  - Set artık geliştirme setidir.
- Bağımsız geri yerleştirme seti mühürlendi ([`datasets/restore-blind-v0/`](datasets/restore-blind-v0/README.md), [0035'te değişenler](docs/decisions/0035-bagimsiz-geri-yerlestirme-seti.md#uygulamada-değişenler-2026-12-30)):
  - 300 vaka, 982 yer tutucu. Yanıtları Qwen3.5 27B, beklenen çıktıları Gemma 4 26B ve Qwen3.5 27B yazdı; 256 vakada birebir uyuştular.
  - Motor bu sette geri yerleştirme yapmadı. Hiçbir test seti motordan geçirmez.
  - Formdaki 70 kararı proje sahibi vermedi: 28'ini sayım kuralı, 24'ünü üçüncü bir model (Mistral Small 3.2), 14'ünü çoğunluk, 1'ini proje sahibi, 3'ünü motorun yazarı verdi. Örneklemin 26 vakasından 25'ini insan okumadı.
  - Yazarlar çözülmeyen sayısını güvenilir yazmıyor; sonraki sette sayıyı araç hesaplamalı.
- Etiketleme iş akışının ilk adımı: kaynakların birleştirilmesi ([karar 0038](docs/decisions/0038-etiketleme-kaynaklarin-birlestirilmesi.md), [kılavuz](docs/labeling.md)):
  - `mahrem-datagen label merge`: adayın span'leri tanıyıcılarla, belgedeki tekrarlarla, sözlüklerle ve verilen tahmin dosyalarıyla (NER) karşılaştırılır. Uyuşmazlık türleri: `eksik`, `bant`, `sinir`, `etiket`, `yapisik`.
  - Adaydaki span'i bir kaynağın bulamaması uyuşmazlık değildir. Elle yazılmış belgelerin hepsi okunur.
  - v0'ın açık bölümünde, NER'siz pilot: 681 belgenin 31'i (%4,6) uyuşmazlık. Modelin yer tutucusuz yazdığı IP, MAC ve seri numaraları (16 belge, 26 değer) ve `gold-v0-001299` yakalanıyor; bir test bunu denetler.
  - `etiket` uyuşmazlıklarının 16'sı da tanıyıcının bilinen yanlışı (hesap numarasını telefon sanması). Sözlük ve tekrar v0'da gerçek bir eksik bulmadı.
  - NER kaynağıyla pilot yapılmadı: bu makinede model yok.
- v0.3.0 yayımlandı: [`mahrem`](https://pypi.org/project/mahrem/0.3.0/) PyPI'de (`mahrem[ner]` ekiyle), [`mahrem-core`](https://crates.io/crates/mahrem-core/0.3.0) crates.io'da, [GitHub Release](https://github.com/thebozturk/mahrem/releases/tag/v0.3.0). NER modeli artık pakette.
  - Tekerlekler yedi hedefte derlendi (musl ve Windows dahil). Kurulu tekerlek 4 işletim sisteminde, Python 3.10 (onnxruntime 1.23.2) ve 3.14 (1.32.0) ile test edildi; NER'in kütüphane bulma ve yükleme testi hepsinde geçti.
  - GitHub'ın macOS kapasitesi yüzünden macOS işleri iki kez iptal oldu, yeniden başlatılınca geçti.
- NER Python paketinde ([paket sayfası](crates/mahrem-py/README.md#names-addresses-and-special-categories)):
  - `mahrem.Ner(model_dir)`, `ner.detect(text)`; `session(ner=...)` ve `mask(..., ner=...)` modeli her mesajda çalıştırır.
  - `mahrem.download_ner()`: commit `0e1001e`'den indirir, dört dosyanın SHA-256'sını denetler. Paket başka hiçbir yerde ağa çıkmaz.
  - `mahrem[ner]` eki: `onnxruntime>=1.23`, `huggingface_hub`. ONNX Runtime kütüphanesi paketin `capi/` dizininden bulunur. 1.23.2 ile de span'ler aynı (Python 3.10 ve macOS Intel bunu alır). musl için tekerlek yok; kullanıcı yolu verir.
  - `ort` yüklenemeyen bir kütüphaneden sonra süreç boyunca bozuk kalıyor (rc.13); `mahrem-ner` yolu önce denetler.
  - Tekerlek 0,54 MB'tan 1,85 MB'a çıktı (macOS arm64). Paket sayfasındaki NER örneği, `MAHREM_NER_MODEL` verilince testte çalışır.
- Model Mahrem'in içinde ([rapor](reports/ner-gold-v0/README.md), [kılavuz](docs/detection.md#ner-model)):
  - Oturum skorlu span alır (`Span::with_score`; Python'da `(start, end, label, score)`). Politikanın eşiği ve belirsizlik bandı uygulanır, bant engellemez; eşit uzunlukta çakışmada yapısal tespit kalır. `conformance/policy.jsonl`'a 5 vaka eklendi.
  - `mahrem-bench predict --ner <model> --onnxruntime <kütüphane>`.
  - Rust'la ölçüm Python'la birebir aynı: açık bölümde sızıntısız belge %94,8 (531/560), zor örneklerde %76,1; etiket tabloları da aynı. Kapalı bölüm yeniden ölçülmedi.
  - Hız (M1 Pro): NER belge başına p50 199 ms, p95 442 ms; tanıyıcılar 2.000 karakterde 0,64 ms.
- `mahrem-ner`'de ön işleme ve çözme ([karar 0037](docs/decisions/0037-ner-calisma-zamani-ve-model-edinme.md#sonuç-doğrulaması)):
  - `Ner::load(model_dir, onnxruntime)` ve `Ner::detect(text)`: 600 karakterlik parçalar, 0,3 eşik, code point konumları. 512 token'ı aşan parça ikiye bölünür.
  - Sözcük bölücü elle yazıldı; karakter sınıfları Python 3.12'nin Unicode verisinden üretilen tablolardır. 7.498 parçanın hepsinde Python'la aynı.
  - Çözme: eşik, çekimser kalma kapısı, etiket başına toplamı en yüksek örtüşmesiz küme (gliner2'nin eşitlik kurallarıyla), karakter konumu.
  - Span'ler ölçümdeki çıktıyla açık bölümün 681, zor örneklerin 82 belgesinin hepsinde aynı; skor farkı en çok 5·10⁻⁴ (ölçüm dosyası skoru üç haneye yuvarlıyor). Bölünen tek parçada skorlar en çok 1,9·10⁻² farklı.
  - CI modelsiz çalışan fixture testlerini koşar (`tools/finetune/ner_golden.py`); modelli testler yereldedir.
- NER'in çalışma zamanı ([karar 0037](docs/decisions/0037-ner-calisma-zamani-ve-model-edinme.md)):
  - `mahrem-ner`'e `ort` 2.0.0-rc.13 (`load-dynamic`) ve C kütüphanesiz `tokenizers` eklendi; `cargo deny` temiz.
  - Deneme: Rust tokenizer'ı Python'la aynı kimlikleri, Rust'tan çalışan ONNX Runtime PyTorch'la aynı adayları verdi (logit farkı en çok 2,2·10⁻⁴).
  - gliner2'nin çekimser kalma kapısı grafiğin dışındaydı; ONNX `null_logits` çıktısıyla yeniden aktarıldı ve doğrulandı (açıkta 753/753, zorda 82/82). Hugging Face'te commit `0e1001e`; PyTorch ağırlıkları değişmedi.
  - Kütüphane ağa çıkmaz; Python'da `mahrem[ner]` modeli sabit SHA'yla, açık bir çağrıyla indirecek.
- İnce ayarlı modelin yayını ([karar 0036](docs/decisions/0036-ince-ayarli-modelin-yayini.md)):
  - Ölçülen model Hugging Face'te [`mahrem-ai/gliner2.5-mahrem-tr-v1`](https://huggingface.co/mahrem-ai/gliner2.5-mahrem-tr-v1) olarak yayınlandı (commit `bde5b68`): PyTorch, ONNX, sorgu adları ve model kartı; Apache-2.0. Depodaki dosyaların özetleri yereldekilerle aynı.
  - Eğitim verisi [`datasets/train-v1/`](datasets/train-v1/README.md) altında, CC BY 4.0; CI altın set biçiminde doğruluyor.
  - Altın setin değer listeleriyle yeniden eğitilmedi; 0023'ün açık sorusu böylece kapandı.
  - CONTRIBUTING'e model ve eğitim verisi katkısı bölümü eklendi. Yeni sürümü kapalı bölümde yalnızca proje sahibi ölçer.
- İnce ayar ([karar 0025](docs/decisions/0025-ince-ayar-secim-protokolu.md), [rapor](reports/finetune-gold-v0/README.md)):
  - GLiNER2.5 KVKK TR eğitim verisi v1 ile CPU'da tam ince ayardan geçti. Üç tohum, 3 epoch; tohum başına 183 dk.
  - Seçim açık bölümde yapıldı: 2. tohumun 2000. adımı, eşik 0,3. Açıkta sızıntısız belge %59,5'ten %94,8'e çıktı; bu sayı seçim yüzünden iyimser.
  - Kapalı bölüm bir kez ölçüldü (v0'da 4. ölçüm): **sızıntısız belge %90,9 (431/474)**, yüksek risk %91,1, yanlış alarm %3,1. Kapı 2'nin sızıntı ölçütü sağlandı. Ölçüm Mahrem'in sentetik metninde; gerçek trafik ölçülmedi.
  - Özel nitelikli kategorilerin korunması kapalıda %91,3. En zayıf etiketler ceza kaydı (%73,5) ve üyelik (%76,7). Zor örneklerde artış küçük: %71,8'den %76,1'e.
  - ONNX'te eşiği geçen span'ler PyTorch'la aynı: açıkta 753/753 parça, zor örneklerde 82/82. 512 token'ı aşan bir parça karşılaştırmaya girmedi.
  - Ağırlıklar yayımlanmadı; bu ayrı bir karar.
- Eğitim verisi v1 üretildi ([üretim notu](docs/training/README.md#üretim-train-v1), [rapor](docs/training/train-v1.report.md)):
  - Qwen3.5 9B 8-bit ile 7.965 örnek: 6.104 kabul, ret %23,4. Hedef 6.000 olduğu için 8.800'lük plan 6.100 kabulde durduruldu.
  - Altın setin iki bölümü ve zor örneklerle karşılaştırıldı: birebir ve yakın kopya 0.
  - Eğitim 5.478, doğrulama 626 belge. `build --stratify` her metin türünden grupların %10'unu doğrulamaya alır; gruplar tek tek bölününce müşteri hizmetleri doğrulamaya hiç düşmemişti.
  - Özel nitelikli kategorilerin span payı %29,3 (altın setin açık bölümünde %17,1). En sık ret gerekçesi Latin dışı harf (%39).
- Bağımsız geri yerleştirme setinin üretim aracı, ilk setteki haliyle (bugünkü hali yukarıda, 0040):
  - Dört komut: `mahrem-datagen restore replies`, `expected`, `merge` ve `build`. İlk ikisi harness'la çalışır ve kaldığı yerden sürer.
  - Açık bölümde span'i olan 560 belge metin türüne göre orantılı bir sıraya dizilir. Beş iş belgelere seçim tohumuyla dağılır; tohum köken kaydına düz yazılır.
  - Yanıt isteminde yer tutucu notu var. Yer tutucusuz yanıt reddedilir; "yer tutucuya benzeyen" ölçütü motorun tanıyıcısından geniş.
  - Yazarlar yanıtı, ilk yazımlı tabloyu ve kılavuzun kurallarını görür. Form `karar.jsonl` ve `karar.md`'dir; örneklem yanıt çalıştırmasının kimliğinden türer.
  - `build` şu durumlarda durur: boş karar, örneklemde %2'yi aşan hata, değiştirilmiş yazar çıktısı ya da bugünkü motorla tutmayan maske.
  - Hiçbir adım geri yerleştirme çağırmaz; bunu bir test aracın kaynağında denetler. Harness'a çalıştırma durumunu okuyan `status` eklendi.
- Bağımsız geri yerleştirme seti kararı ([karar 0035](docs/decisions/0035-bagimsiz-geri-yerlestirme-seti.md)):
  - Kapı 2'nin geri yerleştirme sayısı `restore-blind-v0`'da bir kez ölçülür; `restore-v0` geliştirme seti olarak kalır.
  - Altın set v0'ın açık bölümünden seçilen belgeler maskelenir, yerel bir LLM gerçek bir iş için yanıt yazar. Beklenen çıktıyı Claude dışındaki iki model ailesi motoru görmeden yazar; uyuşmazlıkta ve %10'luk örneklemde karar proje sahibinin. 300 vaka.
  - Set motor geri yerleştirme yapmadan mühürlenir; ilk ölçüm ne çıkarsa Kapı 2'nin sayısıdır.
  - `restore-v0`'ın README'si düzeltildi: beklenen çıktılarını anadili Türkçe biri henüz okumadı.
- Altın set etiketlerinin onayı ([karar 0034](docs/decisions/0034-altin-set-etiketlerinin-onayi.md)):
  - v0'ın etiketleri üreticinindir ve 50 belgelik örneklemle denetlendi. README, altın set formatı ve veri setleri sayfası artık bunu yazıyor; "human-verified" ifadesi kalktı. 0006'nın insan onayı maddesinin yerini 0034 aldı.
  - v1'de her etiket etiketleme iş akışından geçer. İnsan, kaynakların uyuşmadığı her belgeyi ve uyuşanlardan %10'luk bir örneklemi okur; örneklemde hatalı belge %2'yi geçerse bölümün tamamını okur.
  - İkinci etiketleyici, açık bölümden 100 belgeyi ön etiket görmeden etiketler; hedef uyum ≥ 0,85 span F1. Gönüllü bulunamazsa v1 beklemez, rapor uyumun ölçülmediğini yazar.
- v0.2.0 yayımlandı: [`mahrem`](https://pypi.org/project/mahrem/0.2.0/) PyPI'de, [`mahrem-core`](https://crates.io/crates/mahrem-core/0.2.0) crates.io'da, [GitHub Release](https://github.com/thebozturk/mahrem/releases/tag/v0.2.0). Oturum, politika, operatörler, kalıba dayalı tanıyıcılar ve gizli bilgiler artık pakette.
- Sahte veri operatörü ([karar 0033](docs/decisions/0033-sahte-veri-operatoru.md), [kılavuz](docs/masking.md#fake-values), [ölçüm](reports/restore-v0-fake/README.md)):
  - `sahte` yalnızca kişi adında ve e-postada vardır; e-posta `example.com`'dadır. Numaralarda politika hatası `kısmi`, `hash` ya da `etiket` önerir.
  - Ad parça parça eşlenir ve cinsiyet korunur; yanıtta tek başına geçen `Elif Hanım` da geri gelir. Sahte adlar sözcük ve yer adı olmayan ayrı listelerden seçilir, girdideki sözcüklerle ve birbiriyle çakışmaz. Uygun ad kalmazsa değer yer tutucu alır.
  - Girdide yazılmış bir sahte değer kaçışa girer. Ek iki yönde de yeniden çekimlenir.
  - Her oturum rastgele bir tohum alır; testler için `SessionOptions::with_seed`, Python'da `seed=`. Yanıtta bulunanlar `Unmasked.fakes`'tedir.
  - Geri yerleştirme setinde sahte değer alan 289 vakanın 285'i (%98,6) geçiyor; geçmeyen 4 vaka etiketle de geçmeyen yabancı adlar. Yanıtlar yeniden yazılarak ölçüldü, gerçek bir LLM'in yazdığı ölçülmedi. Etiketle sonuç 535/539'da kaldı.
  - Ölçümde bulunan hata düzeltildi: `ʼ` (U+02BC) sözcük sınırı sayılmıyordu, bilinen değer araması da bundan etkileniyordu.
  - `conformance/fakes.jsonl`'da 14 vaka var; toplam 168. `mahrem-bench restore --operator sahte`. ROADMAP'in operatörler maddesi tamamlandı.
- Operatörler: kısmi maske ve anahtarlı hash ([karar 0032](docs/decisions/0032-operatorler.md), [kılavuz](docs/masking.md#operators)):
  - `kısmi` etikete göre sabittir: `*********46`, `**** **** **** 1111`, `a***@example.com`. Yalnızca biçimi bilinen numaralarda ve e-postada vardır.
  - `hash`, HMAC-SHA256'nın ilk 12 hanesidir: `<TCKN_h3f9a2c1b4e7d>`. Anahtar zorunludur, en az 16 bayttır ve politika dosyasına yazılmaz. Python'da `hash_key=` ya da `MAHREM_HASH_KEY`.
  - İkisi de geri yerleştirilmez ve yalnızca `maskele` ile kullanılır. `log-temizleme` artık hash kullanır ve anahtar ister.
  - Çekirdeğin ilk bağımlılıkları `hmac` ve `sha2`. `Session::with_policy` ve `with_options` artık `Result` döndürüyor.
  - `conformance/operators.jsonl`'da 14 vaka var. Geri yerleştirme 535/539'da kaldı.
- Gizli bilgi tanıyıcıları ([karar 0031](docs/decisions/0031-gizli-bilgiler.md), [kılavuz](docs/detection.md#secrets), [ilk ölçüm](reports/gold-v0-secrets/README.md)):
  - Bağlamsız, biçimle bulunanlar: sağlayıcı önekli API anahtarı, JWT ve özel anahtar.
  - Yalnızca önündeki bağlam sözcüğüyle bulunanlar: parola, PIN, CVV ve tek kullanımlık kod. Rastgelelik yalnızca bağlamla ölçülür.
  - Açık bölümde `SECRET`'ın korunması %0'dan %83,9'a çıktı (26/31), fazla tahmin yok; zor örneklerde 6/6. Sızıntısız belge %15,4'ten %16,2'ye çıktı.
  - Geliştirme sayısıdır: değerleri projenin üreticisi yazdı, kapalı bölümde ölçülmedi. Geri yerleştirme 535/539'da kaldı.
- Politika dosyası ([karar 0030](docs/decisions/0030-politika-dosyasi.md), [başvuru](docs/policy.md)):
  - YAML, sürüm 1: taban ön ayar, `default`, `labels`, `values.allow`, `values.deny`. Bilinmeyen alan hatadır. Her hata satır ve sütun verir, listedeki değeri yazmaz.
  - Yeni crate'ler: `mahrem-policy` dosyayı okur (`yaml-rust2`'nin olay akışı), `mahrem-cli` `mahrem policy check`'i verir. İkisi de yayımlanmıyor; çekirdek bağımlılıksız kaldı.
  - Python'da `Policy.load`, `Policy.from_yaml` ve `PolicyFileError`. `conformance/policy-files.jsonl`'da 22 vaka.
- Ön ayarlar ve değer listeleri ([karar 0029](docs/decisions/0029-on-ayarlar-ve-deger-listeleri.md), [kılavuz](docs/masking.md#presets)):
  - `kvkk-katı`: m.6 engellenir, gerisi maskelenir, bant 0,2'den başlar.
  - `log-temizleme`: her şey maskelenir, hiçbir şey engellenmez.
  - İzin listesindeki değer engeli de geçer. Engel listesindeki değer her mesajda aranır ve etiketinin eylemini alır. Değerler hiçbir çıktıya yazılmaz.
  - Açık bölümde bütün span'ler verilince `kvkk-katı` 681 belgenin 237'sini (%34,8) engelliyor; altın sette m.6 gerçek trafikte olduğundan sık.
- Politika ([karar 0028](docs/decisions/0028-politika-eylemleri-ve-belirsizlik-bandi.md), [kılavuz](docs/masking.md#policy)): her etiketin bir eylemi (`maskele`, `engelle`, `uyar`, `izin`), eşiği ve belirsizlik bandı var.
  - Mesajda en katı eylem kazanır. `engelle` hata döndürür (Rust'ta `Blocked`, Python'da `BlockedError`). Hata yalnızca etiketi ve konumu taşır. Engellenen mesaj oturumu değiştirmez.
  - Bantta (varsayılan 0,3–0,5) kalan tespit maskelenir ve belirsiz diye işaretlenir. Bant engellemeyi tetiklemez.
  - Bugün banda yalnızca tek haneli IPv4 düşüyor. Açık bölümde bantta tespit yok; geri yerleştirme 535/539'da kaldı.
  - `conformance/policy.jsonl`'da 16 vaka var. Python'da `session(min_score=)` kalktı, yerine `policy` geldi.
- Paket sayfaları ([`mahrem-core`](crates/mahrem-core/README.md), [`mahrem`](crates/mahrem-py/README.md)) 0.2.0'ı anlatıyor: oturum, bilinen değerler, kalıba dayalı tanıyıcılar ve 0.1'den geçiş. Örnekleri testler çalıştırıyor: Rust'ta doctest, Python'da `test_readme.py`.
- Kalıba dayalı tanıyıcılar: plaka, pasaport, IP, MAC, seri numarası ve IMEI ([karar 0027](docs/decisions/0027-kaliba-dayali-taniyicilar.md), [ilk ölçüm](reports/gold-v0-patterns/README.md)).
  - Açık bölümde beş etiketin korunması %0'dan %93,6–100'e, bütün etiketlerde sızıntısız belge oranı %11,1'den %15,4'e çıktı. Yapısal kapsam değişmedi.
  - Seri numarası yalnızca bağlamla bulunur. Sayılar geliştirme sayısıdır: değerleri projenin üreticisi yazdı, kapalı bölümde ölçülmedi.
  - Fazla tahminlerin 25'i altın setteki boşluk: modelin metne kendisi yazdığı IP, MAC ve seri numaraları etiketsiz kalmış.
- Oturum bildiği değerleri her mesajda arar ([karar 0026](docs/decisions/0026-oturum-bildigi-degerleri-arar.md)): NER'in ikinci kez kaçırdığı değer de aynı yer tutucuyla maskelenir. Açık bölümde, yalnızca ilk geçişler verilince sonraki 266 geçişin 264'ü maskelendi (önceden 41). Bedeli: sözcük olan bir ad ("Umut") sözcük olarak da maskelenir.
- Eğitim verisinin tanımı ([`docs/training/`](docs/training/README.md); kararlar [0023](docs/decisions/0023-egitim-verisinin-bilesimi.md), [0024](docs/decisions/0024-gliner-sorgu-adlari.md), [0025](docs/decisions/0025-ince-ayar-secim-protokolu.md)):
  - 240 senaryo; zayıf etiketlere ağırlık (özel nitelikli payı %23'ten %39'a); altın setle örtüşmeyen değer listeleri. Örtüşmeyi bir test denetler.
  - Her etikete tek Türkçe sorgu adı; 25'i başlangıç modelinin adı.
  - Seçim protokolü eğitimden önce yazıldı: seçim açık bölümde, kapalı bölüm sonda bir kez.
  - `build` raporu tekrarları kaynağa göre yalnızca sayı olarak yazar; `--against` dosyalarının kimlikleri rapora girmez.
- Veri üretiminin denetimi ([kılavuz](docs/datagen.md#akış)): yer tutucuya yapışık metin (`{E_POSTA_1}.com`) `yapisik-metin` gerekçesiyle reddedilir; açık bölümde yalnızca `gold-v0-001299`'a uyar. Ret gerekçesine model metni yazılmaz, özet ana gerekçeye göre toplanır. Modelin açılışsız `</think>`'ten önce yazdığı taslak atılır (eğitim verisi pilotunda 36 metnin birinde metin iki kez yazılmıştı).
- Veri üretimi eğitim verisi girdilerini alır ([kılavuz](docs/datagen.md#eğitim-verisi-girdileri)): plan dosyasında senaryo, etiket ağırlığı ve değer listesi dosyaları. Listesi verilen etikette (özel nitelikli kategoriler, kurum, adlar) çekirdeğin listeleri kullanılmaz; dosyaların özeti köken kaydına girer. Dosya verilmezse altın setin üretimi değişmez.
- İnce ayarın ön denemesi ([karar 0022](docs/decisions/0022-gliner2.5-onnx-ve-egitim-ortami.md)); betikler `tools/finetune/`.
  - GLiNER2.5 ONNX'e aktarıldı. ONNX Runtime'da eşiği geçen span'ler PyTorch'la birebir aynı: açık bölümde 660/660, zor örneklerde 82/82.
  - Eğitim bu makinede CPU'da tam ince ayarla yapılacak: batch 8 ile adım başına 1,93 sn. MPS 2,7 kat yavaş.
- Geri yerleştirme çekirdeği ([kılavuz](docs/masking.md); kararlar [0019](docs/decisions/0019-etiket-bicimi-ve-numaralandirma.md), [0020](docs/decisions/0020-ek-cekimi.md), [0021](docs/decisions/0021-bozuk-etiket-ve-kacis.md)):
  - `Session`: `mask`, `mask_with`, `unmask`. Python'da `mahrem.session()` ve `mahrem.mask()`.
  - Tespit yalnızca yapısal; ad, adres ve kurum span olarak verilir. Tek operatör etiket. Eşleme yalnızca bellekte.
  - Ek koruması ve okunuşa göre ek uyumu. Çevrilen ve bozulan yer tutucular çözülür, uydurulanlar sayılır. Girdideki yer tutucular kaçışa girer.
  - `harmony.rs`, çekirdeğe `suffix` olarak taşındı; veri üretimi aynı kodu kullanır.
  - `Label` ve `Entity` `#[non_exhaustive]` oldu. Bu kırıcı bir değişiklik; CHANGELOG'da yazılı.
- Geri yerleştirme seti v0 ([`datasets/restore-v0/`](datasets/restore-v0/README.md)): 539 vaka, motordan önce commit'lendi.
  - [İlk ölçüm](reports/restore-v0/README.md): **535/539 (%99,3)**. Sonrasında düzeltme yapılmadı.
  - **Kapı 2'nin geri yerleştirme ölçütü (≥ %99) geliştirme setinde sağlandı.** Geçmeyen 4 vaka, sözlüğe bilerek alınmayan yabancı adlar.
  - Bu bir geliştirme sayısıdır: set ve motor aynı yazardan (LLM) çıktı.
  - `mahrem-bench restore` raporu yazar. Rust ve Python testleri sonucu bu raporla karşılaştırır. API sözleşmesi `conformance/session.jsonl`'da (14 vaka).
- Model kararı ([karar 0018](docs/decisions/0018-model-karari-gliner2.5-ince-ayar.md)): GLiNER2.5 KVKK TR'den (`newmindai/gliner2.5-kvkk-tr-v2`) Mahrem'in etiket kümesiyle ince ayar. Hazırlık aşaması tamamlandı; etiketleme iş akışı v0.5'e taşındı.
- [Aday modeller altın set v0'da ölçüldü](reports/candidates-gold-v0/README.md). Yedi hazır model, tek başına ve yapısal tanıyıcılarla birlikte ölçüldü; metrik bütün etiketlerde sızıntısız belge oranı. Adaptör: `tools/candidates/predict.py`.
  - En iyi tek aday GLiNER2.5 KVKK TR (newmindai): yapısal tanıyıcılarla kapalı bölümde %49,8. BERTurk KVKK NER (btniq) ile birlikte %65,0; Kapı 2 %80 istiyor.
  - İngilizce ya da Türkçesiz çok dilli modeller (OpenAI Privacy Filter, GLiNER2-PII) %23–28'de. Presidio'nun varsayılan kurulumu Türkçe sözcükleri kişi adı sanıyor.
  - En zayıf alan KVKK m.6 özel nitelikli kategoriler: en iyi aday %38–44 koruyor.
- v0.1.0 yayımlandı: [`mahrem`](https://pypi.org/project/mahrem/) PyPI'de, [`mahrem-core`](https://crates.io/crates/mahrem-core) crates.io'da, [GitHub Release](https://github.com/thebozturk/mahrem/releases/tag/v0.1.0).
- Kapı 1 geçildi ([karar 0017](docs/decisions/0017-vkn-ve-yaziyla-numaralar.md), [ikinci rapor](reports/gold-v0-structural-2/README.md)): yapısal korunma kapalı bölümde %99,5, açıkta %100. Kalan yanlış etiketler:
  - 5 ile başlayan 10 haneli hesap numarası telefon sanılıyor;
  - checksum'ı tutan hesap numarası VKN sanılıyor;
  - kapalı bölümde 2 IBAN kaçıyor, içine bakılmadı.
- Altın set v0: açık bölüm [`datasets/gold-v0/`](datasets/gold-v0/README.md) altında (681 belge); kapalı bölüm 603 belge, özeti `32a844611ea6185b0a71168ad35e242effe33f641c2329e6e1b9daa3d3f95234`.
  - Elle yazılmış belge yok ([karar 0015](docs/decisions/0015-v0-elle-yazilmis-belge-yok.md)).
  - Metin türü sapmaları kabul edildi; ayrıntı [composition.md](docs/gold-set/composition.md)'de.
- Daha önce:
  - [ilk açık rapor](reports/gold-v0-structural/README.md) (yapısal baz çizgisi);
  - ilk yayın v0.0.1 ve yayın akışı ([karar 0013](docs/decisions/0013-yayin-akisi.md));
  - sahte e-postalar yalnızca `example.com` ([karar 0016](docs/decisions/0016-sahte-eposta-example-com.md));
  - tohumların gizliliği ([karar 0014](docs/decisions/0014-tohumlarin-gizliligi.md));
  - benchmark CLI, yapısal tanıyıcılar, veri üretimi hattı, harness ve LLM istemcisi;
  - altın set şeması ve yönerge 0.2.0.

## Sıradaki

1. Etiketleme iş akışının kalan adımları ([0034](docs/decisions/0034-altin-set-etiketlerinin-onayi.md), [kılavuz](docs/labeling.md)): uyuşmazlıkta yerel LLM önerisi (`label suggest`); Argilla'ya aktarım, geri alım, %10 örneklem ve %2 kuralı; ikinci etiketleyici uyumu. Önce NER kaynağıyla pilot.
2. Kapı 2'nin geri yerleştirme ölçütü: `restore-blind-v1`'in üretimi ([0040](docs/decisions/0040-bagimsiz-set-uc-yazar-ve-sayim.md)). Yanıtlar ve üç yazar yerel uçta çalışır; sonra karar formu, mühür ve tek ölçüm.

## Yarım kalan iş

Geri yerleştirme setinin beklenen çıktılarını anadili Türkçe biri okumalı.

## Açık sorular

- Sözlükte olmayan yabancı adların okunuşu yazımdan nasıl tahmin edilmeli: kuralla mı, küçük bir modelle mi?
- Metin türü başına senaryo az olunca (müşteri hizmetlerinde 16) türlerin payı iki bölüme dengesiz dağılıyor. Bölüm başına 1.000 belgeye çıkarken senaryo sayısı artırılmalı mı?
- `mahrem-llm` yalnızca `http` konuşuyor. TLS ilk uzak uçla (gateway) gelecek. Ancak `reqwest`'in TLS kökleri CDLA-Permissive-2.0 lisanslı ve bu lisans izin listesinde yok.

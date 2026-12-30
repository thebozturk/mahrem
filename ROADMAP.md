# Yol haritası

Mahrem takvimle değil, ölçüm kapılarıyla ilerler. Bir sonraki aşamaya, önceki kapının ölçütleri sağlandığında geçilir. Bu yüzden bu belgede tarih yoktur. Her kapının sonuçları sürüm raporunda açıkça yayınlanır.

> Şu an: **v0.5** (model katmanı) aşamasındayız.

```mermaid
flowchart LR
    H["Hazırlık<br/>ölçüm ve veri"] -->|"model kararı"| V01["v0.1<br/>yapısal tanıyıcılar"]
    V01 -->|"Kapı 1"| V05["v0.5<br/>model katmanı"]
    V05 -->|"Kapı 2"| V10["v1.0<br/>kütüphane ve gateway"]
    V10 -->|"Kapı 3"| V1X["v1.x<br/>adaylar"]
    V1X --> V2["v2<br/>derinlik"]

    classDef current stroke-width:3px
    class V05 current
```

## Nasıl ölçüyoruz?

- **Ana metrik sızıntısız belge oranıdır:** hiçbir kişisel verisi açıkta kalmamış belgelerin oranı. Varlık düzeyinde %90 recall, 5 kişisel veri içeren mesajların yaklaşık %41'inde en az bir sızıntı demektir (1 − 0,9⁵). Bu yüzden kapılar kategori recall'una değil, bu orana bağlıdır.
- **Altın setin açık ve kapalı bölümü vardır.** Açık bölüm CC BY 4.0 ile yayınlanır. Kapalı bölüm modellerin eğitim verisine karışmasın diye yayınlanmaz; her sürümde SHA-256 özeti yayınlanır, her ana sürümde açılıp yenilenir.
- **Her sürüm raporunda iki sayı yer alır:** açık bölüm ve kapalı bölüm sonucu.

## Hazırlık: ölçüm ve veri

Durum: **tamamlandı**. Model kararı: GLiNER2.5 KVKK TR'den ince ayar ([karar 0018](docs/decisions/0018-model-karari-gliner2.5-ince-ayar.md), [aday raporu](reports/candidates-gold-v0/README.md)). Etiketleme iş akışı v0.5'e taşındı.

- [x] Repo iskeleti, CI ve tedarik zinciri denetimi (cargo-deny, cargo-audit, SHA'ya sabitlenmiş Action'lar)
- [x] Doğrulayıcılar: TCKN/YKN, VKN, IBAN (mod 97), kart (Luhn); ortak test seti
- [x] Altın set v0: açık ve kapalı bölüm
- [x] Etiketleme yönergesi ve zor örnekler seti
- [x] Rust harness ve LLM istemcisi (`mahrem-harness`, `mahrem-llm`)
- [x] Aday modellerin altın sette ölçülmesi

**Çıkış kapısı: model kararı.** Ölçüme göre üç yoldan biri seçilir: hazır bir model, ince ayar ya da yeni bir model.

## v0.1: yapısal tanıyıcılar

Durum: **tamamlandı**, v0.1.0. Kapı 1 geçildi: altın set v0'ın kapalı bölümünde yapısal korunma %99,5 ([rapor](reports/gold-v0-structural-2/README.md)).

v0.1 bilerek dar tutulur. Bu kısım kesin çalışır ve tek başına işe yarar.

- [x] Serbest metinde TCKN/YKN, VKN, IBAN, kart, telefon ve e-posta tespiti
- [x] Düzensiz yazımın normalleştirilmesi: boşluklu, tireli ve bölünmüş numaralar
- [x] Türkçe harf dönüşümü (`İ` → `i`, `I` → `ı`)
- [x] Rust çekirdeği ve Python paketi (`pip install mahrem`)
- [x] Benchmark CLI ve ilk açık rapor

**Kapı 1:** yapısal recall ≥ %99; sızıntı baz çizgisi ölçülüp yayınlanır.

## v0.5: model katmanı

Durum: **sürüyor**

- [x] Türkçe PII modelinin ince ayarı: GLiNER2.5 KVKK TR'den, Mahrem'in etiket kümesiyle ([karar 0018](docs/decisions/0018-model-karari-gliner2.5-ince-ayar.md)). Kapalı bölümde sızıntısız belge %90,9 ([rapor](reports/finetune-gold-v0/README.md))
- [ ] Etiketleme iş akışı: tanıyıcılar, NER ve sözlükler her belgede çalışır; yerel LLM yalnızca uyuşmazlıkta öneri yazar; kararı insan verir, ikinci etiketleyiciyle uyum ölçülür ([0034](docs/decisions/0034-altin-set-etiketlerinin-onayi.md))
- [ ] Ad, adres, kurum ve çocuk verisi (Türkçe NER, ONNX)
- [x] Kalıba dayalı tanıyıcılar: plaka, pasaport, IP, MAC, seri numarası ve IMEI ([0027](docs/decisions/0027-kaliba-dayali-taniyicilar.md), [ilk ölçüm](reports/gold-v0-patterns/README.md))
- [x] API anahtarı ve benzeri sırlar: sağlayıcı önekleri ve rastgelelik ([0031](docs/decisions/0031-gizli-bilgiler.md), [ilk ölçüm](reports/gold-v0-secrets/README.md))
- [x] Operatörler: etiket (`<KİŞİ_1>`), kısmi maske, anahtarlı hash, Türkçe sahte veri (ad ve e-posta) ([0032](docs/decisions/0032-operatorler.md), [0033](docs/decisions/0033-sahte-veri-operatoru.md))
- [x] Tutarlı numaralandırma: aynı değer oturum boyunca aynı etiketi alır
- [x] Politika modeli: etiket başına eylem (maskele, engelle, uyar, izin) ve belirsizlik bandı ([0028](docs/decisions/0028-politika-eylemleri-ve-belirsizlik-bandi.md))
- [x] Politika dosyası (YAML), değer listeleri, öteki ön ayarlar ve CLI ([0029](docs/decisions/0029-on-ayarlar-ve-deger-listeleri.md), [0030](docs/decisions/0030-politika-dosyasi.md), [başvuru](docs/policy.md))
- [x] Türkçe ek uyumu ve geri yerleştirme: "<KİŞİ_1>'e" → "Ayşe'ye"; yabancı adlarda okunuşa göre ek ("Mike'ın"). Geri yerleştirme setinde %99,3 ([rapor](reports/restore-v0/README.md))
- [ ] Bağımsız geri yerleştirme seti: gerçek LLM yanıtları, beklenen çıktıyı motoru görmeyen yazarlar yazar, set mühürlenir ve bir kez ölçülür ([0035](docs/decisions/0035-bagimsiz-geri-yerlestirme-seti.md))

**Kapı 2:** sızıntısız belge ≥ %80; geri yerleştirme ≥ %99, bağımsız sette bir kez ölçülür ([0035](docs/decisions/0035-bagimsiz-geri-yerlestirme-seti.md)). Ölçüldü: %95,7, ölçüt sağlanmadı ([rapor](reports/restore-blind-v0/README.md)).

## v1.0: kütüphane ve gateway

- [ ] OpenAI uyumlu Rust gateway, streaming dahil; uygulamada yalnızca `base_url` değişir
- [ ] LiteLLM guardrail adaptörü
- [ ] Çok turlu sohbet, tool call ve ek dosya politikası
- [ ] Vault erişim kontrolü: geri çevirme ayrı yetki ister
- [ ] KVKK m.6 bağlam katmanı (sağlık, din, etnik köken gibi özel nitelikli veri)
- [ ] Playground ve OpenAI istemci sarmalayıcısı (`mahrem.wrap(client)`)
- [ ] Yanıt kalitesi ölçümü: maskeli ve maskesiz yanıt farkı

**Kapı 3:**

- sızıntısız belge ≥ %90, yüksek riskli kategorilerde (TCKN/YKN, VKN, IBAN, kart, KVKK m.6) ≥ %99;
- gerçek kurumsal veri üzerinde ölçüm (veri kurum dışına çıkmaz, yalnızca kategori bazında sonuç yayınlanır);
- takma adlandırılmış verinin hukuki durumu için hukukçu görüşü.

## v1.x: adaylar ve entegrasyon

Bu aşamadaki maddeler adaydır. Sıralarını v1.0 ölçümü ve kullanıcı ihtiyacı belirler; kapılar v1.0 sonrasında tanımlanır.

- RAG bileşenleri (LangChain, LlamaIndex) ve kalıcı etiket kapsamı: aynı kişi bir bilgi tabanında oturumlar arası aynı etiketi alır
- Genelleştirme operatörleri ve etiket ipuçları (`<KİŞİ_1 cinsiyet=kadın>`, varsayılan kapalı)
- Red-team hattı ve açık Türkçe PII leaderboard
- Kod ve PR tarayıcı (GitHub Action)
- Tarayıcı eklentisi ve TypeScript paketi (WebAssembly)
- Log hattı: Fluent Bit, Vector, Kafka
- MCP sunucusu, toplu işleme (CSV, JSONL, Parquet), Helm chart
- Ajan çalışma zamanı önizlemesi (`mahrem-agents`): maskelenmemiş verinin dış modele gitmesini politika olarak engeller

## v2: derinlik

- Ajan çalışma zamanının kararlı API'si: dayanıklı yürütme, denetim ağacı, araç yalıtımı (WebAssembly, sandbox)
- DOCX, PDF ve görsel (OCR)
- Türk dilleri: Azerice, Kazakça, Özbekçe

Kurumsal özellikler (Mahrem Enterprise) bu yol haritasında yer almaz.

## Mahrem ne değildir?

- **Anonimleştirme aracı değildir.** Geri çevrilebilen operatörler (etiket, sahte veri) hukuken takma adlandırmadır; veri, eşleme anahtarını tutan kurum için kişisel veri olmaya devam eder.
- **Hukuki uyum garantisi vermez.** Mahrem bir teknik önlemdir; KVKK uyumunu tek başına sağlamaz.
- **Barındırılan bir servis değildir.** Tamamen kurum içinde, internet erişimi olmadan çalışır.
- Prompt injection ve halüsinasyon koruması kapsam dışıdır.

## Katkı

Bir maddeye katkı vermek ya da v1.x adaylarının sırası hakkında görüş bildirmek için issue açın ve ilgili aşamayı belirtin. Kurallar için [CONTRIBUTING.md](CONTRIBUTING.md).

---

## English

Mahrem moves forward by measurement gates, not by dates: each phase starts only when the previous gate's criteria are met. The main metric is the leak-free document rate, measured on a gold set with an open part (CC BY 4.0) and a closed part whose SHA-256 digest is published with every release.

| Phase | Focus | Exit gate |
| --- | --- | --- |
| Preparation (done) | Gold set, harness, model evaluation | Model decision (met: fine-tuning) |
| v0.1 (released, 0.1.0) | Structural recognizers (TCKN, VKN, IBAN, card, phone, e-mail), Python package, benchmark CLI | Structural recall ≥ 99% (met: 99.5%) |
| v0.5 (current, 0.3.0 released) | Turkish NER (fine-tuned), labeling workflow, operators, suffix-aware restoration | Leak-free documents ≥ 80%, restoration ≥ 99% |
| v1.0 | OpenAI-compatible gateway, LiteLLM adapter, vault access control, KVKK Art. 6 layer | Leak-free documents ≥ 90% (≥ 99% for high-risk data), real-data evaluation, legal review |
| v1.x | Candidates: RAG, browser extension, log pipelines, MCP server, agent runtime preview | Defined after v1.0 |
| v2 | Stable agent runtime API, documents and OCR, other Turkic languages | Defined after v1.0 |

Reversible masking is pseudonymization, not anonymization. Mahrem is a technical safeguard and does not by itself guarantee legal compliance.

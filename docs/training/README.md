# Eğitim verisi

GLiNER2.5 KVKK TR'nin ince ayarı için sentetik eğitim verisinin tanımı ([0018](../decisions/0018-model-karari-gliner2.5-ince-ayar.md)). Veri, altın setle aynı hatla, [`mahrem-datagen`](../datagen.md) ile üretilir. Neden böyle kurulduğu [0023](../decisions/0023-egitim-verisinin-bilesimi.md)'te yazılı.

| Dosya | İçerik |
| --- | --- |
| [`scenarios-train-v1.toml`](scenarios-train-v1.toml) | Metin türü başına 30 senaryo, toplam 240. Altın setin senaryolarından ayrıdır. |
| [`weights-train-v1.toml`](weights-train-v1.toml) | Etiket ağırlıkları: KVKK m.6 özel nitelikli kategoriler, kurum ve tarih ağırlıklı. |
| [`values-train-v1.toml`](values-train-v1.toml) | Özel nitelikli kategoriler, üyelik, kurum ve kişi adları için değer listeleri. Altın setin listeleriyle örtüşmez. |
| [`query-names.toml`](query-names.toml) | Her etiketin modele verilen Türkçe sorgu adı ([0024](../decisions/0024-gliner-sorgu-adlari.md)). |

## Kim yazdı

- Senaryoları ve değer listelerini Claude (Anthropic) yazdı. Kurum, parti, dernek, sendika ve vakıf adları uydurmadır. Okul adlarındaki ünlüler gerçek kişilerdir.
- Metinleri, altın seti yazan Gemma'dan farklı bir model ailesi yazar: Qwen3.5 9B.
- Değerleri ve span'leri `mahrem-datagen` yerleştirir; etiketler yapım gereği doğrudur.

## Altın setten ayrım

Eğitim verisi altın setten dört katmanda ayrıdır:

1. **Model:** Metni başka bir model ailesi yazar.
2. **Senaryo:** Altın setin senaryoları kullanılmaz.
3. **Değer:** Altın setin değerleri kullanılmaz. Adres, yapısal numaralar ve biyometrik kodlar çekirdeğin rastgele üreticilerinden gelir; ezberlenecek bir liste yoktur.
4. **Metin:** `build --against` eğitim verisini altın setin iki bölümüyle ve zor örneklerle karşılaştırır. Birebir ve yakın kopyalar atılır; rapor kaynağa göre yalnızca sayıları yazar.

Senaryo ve değer ayrımını `crates/mahrem-datagen/tests/training_inputs.rs` denetler:
- senaryolar altın senaryolarla sözcük benzerliğinde 0,5'in altında;
- değerler çekirdeğin üreticilerinden örneklenen değerlerle örtüşmüyor, biri ötekini sözcük olarak içermiyor;
- kurum ve üyelik adları çekirdeğin marka sözcüklerini, yer adlarını ve kişi adlarını taşımıyor;
- her değer tek bir etiketin listesinde;
- sorgu adları her etiketi bir kez kapsıyor.

## Kullanım

Plan dosyası, bu dosyaları `[job]` tablosunda yollarıyla verir ([kılavuz](../datagen.md#eğitim-verisi-girdileri)):

```toml
[job]
scenarios = "scenarios-train-v1.toml"
weights = "weights-train-v1.toml"
values = "values-train-v1.toml"
```

Doğrulama kümesi senaryo grubuyla ayrılır: `build --open-share 0.1`. Açık bölüm doğrulama, kapalı bölüm eğitim kümesidir.

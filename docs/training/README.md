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

Doğrulama kümesi senaryo grubuyla, metin türüne göre katmanlı ayrılır: `build --open-share 0.1 --stratify`. Her türün senaryo gruplarının %10'u doğrulamaya düşer. Açık bölüm doğrulama, kapalı bölüm eğitim kümesidir.

## Üretim: train-v1

| | |
| --- | --- |
| Model | `mlx-community/Qwen3.5-9B-8bit`, sürüm `16daa4818c54ce5f5436f929d52542eb65bbed9d`; düşünme kapalı, sıcaklık 0,9 |
| `mahrem-datagen` | üretim `f02f6f6`, `build` `2bfee45` |
| Plan | 8.800 örnek; 6.100 kabulde durduruldu, 835 örnek başlatılmadı |
| Sonuç | 7.965 örnek: 6.104 kabul, 1.861 ret (%23,4), başarısız 0 |
| Tekrar | 0: altın setin iki bölümüyle, zor örneklerle ve kendi içinde, birebir ve yakın |
| Bölme | eğitim 5.478, doğrulama 626 belge; doğrulamada her türden 3 senaryo grubu |
| Rapor | [`train-v1.report.md`](train-v1.report.md) |

- **Erken durdurma:** Hedef 6.000 kabuldü ([0023](../decisions/0023-egitim-verisinin-bilesimi.md)). Örnekler sırayla işlenir ve her örneğin içeriği tohumla, ötekilerden bağımsız çekilir; başlatılmayan son 835 örnek dağılımı değiştirmez.
- **Etiket payları:** Özel nitelikli kategoriler span'lerin %29,3'ü, kurum %8,2'si. Altın setin açık bölümünde %17,1 ve %4,4. Ağırlıklarla hedeflenen %39'un altında kaldı: özel nitelikli yer tutucular daha sık eksik yazıldı ve ağırlıklar log türlerine uygulanmıyor.
- **Bölme:** Gruplar önce tek tek bölündü. Müşteri hizmetlerinin 30 grubunun hiçbiri doğrulamaya düşmedi; bu tür eğitimin %34'ü. Bunun üzerine `--stratify` eklendi. Bölme tohumu değişmedi.

Veri [`datasets/train-v1/`](../../datasets/train-v1/README.md) altında, CC BY 4.0 ([0036](../decisions/0036-ince-ayarli-modelin-yayini.md)).

Ret gerekçeleri:

| Gerekçe | Sayı | Not |
| --- | ---: | --- |
| `yabanci-alfabe` | 725 | Türkçe metinde Çince ya da Kiril sözcük |
| `eksik-yer-tutucu` | 268 | İlk beşi özel nitelikli: cinsel yaşam 35, inanç 17, genetik 15, ceza kaydı 13, etnik köken 12 |
| `bilinmeyen-yer-tutucu` | 206 | En sık `KIYET_1` (26), `KIYAFET_1`'in yanlış yazımı |
| `ek-uyumsuz` | 158 | Çoğu üyelikte |
| `ham-ad` | 150 | |
| `yapisik-metin` | 97 | |
| `ham-eposta` | 84 | |
| `deger-cakismasi` | 80 | |
| `ham-numara` | 42 | |
| `bozuk-yer-tutucu` | 34 | |
| `zor-durum-uygulanamadi` | 9 | |
| `uzunluk-siniri` | 5 | |
| `dogrulayici-HonorificInside` | 3 | |

## Yayınlanan model

| | |
| --- | --- |
| Model | [`mahrem-ai/gliner2.5-mahrem-tr-v1`](https://huggingface.co/mahrem-ai/gliner2.5-mahrem-tr-v1), Apache-2.0 ([0036](../decisions/0036-ince-ayarli-modelin-yayini.md)) |
| Hangi checkpoint | 2. tohum, 2000. adım; seçim [0025](../decisions/0025-ince-ayar-secim-protokolu.md)'e göre |
| Ölçüm | [rapor](../../reports/finetune-gold-v0/README.md): kapalı bölümde sızıntısız belge %90,9 |
| İçerik | PyTorch (`model.safetensors`), ONNX (`onnx/`), [`query-names.toml`](query-names.toml), model kartı |
| Hugging Face commit | `0e1001e60e9bfd9e3fc9b4676028e463d2a19809`; ilk yükleme `bde5b68`, ONNX'te `null_logits` yoktu ([0037](../decisions/0037-ner-calisma-zamani-ve-model-edinme.md)) |
| `model.safetensors` (SHA-256) | `7530399196c38c5b90b3ea10ac3201a921e69986ea21f135a63d6f122e919bb8` |
| `onnx/model.onnx` (SHA-256) | `8f1369402cf6f6362e9420dab9222bccda54e6f4e28247571586714d6dcebfc5` |
| `onnx/model.onnx.data` (SHA-256) | `0ccb3d730518e055259ba81e391d16a85c83e18352de83a42f0c95bbadd40f5a` |
| `tokenizer.json` (SHA-256) | `b107e2e5998e7429491aaae7807d8b0815ff3e06fcb5ba95bc6a35c9b93185c5` |

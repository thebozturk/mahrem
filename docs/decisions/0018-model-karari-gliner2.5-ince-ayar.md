# 0018: Model kararı: GLiNER2.5 KVKK TR'den ince ayar

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

Hazırlık aşamasının çıkış kapısı model kararıdır: hazır bir model, ince ayar ya da yeni bir model ([ROADMAP](../../ROADMAP.md)). Yedi hazır PII/NER modeli altın set v0'da ölçüldü ([aday raporu](../../reports/candidates-gold-v0/README.md)). Kapalı bölümde, bütün etiketler sayıldığında, Mahrem'in yapısal tanıyıcılarıyla birlikte sızıntısız belge oranları:

- En iyi tek aday `newmindai/gliner2.5-kvkk-tr-v2` (GLiNER2.5 KVKK TR): %49,8. Adreste %99, kişide %96 koruyor, yanlış alarmı %6,2.
- BERTurk KVKK NER ile birlikte: %65,0.
- Türkçe eğitimi olmayan modeller: %23–28.

Kapı 2 %80 istiyor. En zayıf alan KVKK m.6 özel nitelikli kategoriler: en iyi aday bunların %38–44'ünü koruyor. Ceza kaydı, kıyafet, genetik veri ve üyelik neredeyse hiç bulunmuyor. Kurum adlarında da %35'te kalıyor.

## Karar

- **İnce ayar yapılır; başlangıç noktası `newmindai/gliner2.5-kvkk-tr-v2`, sürüm `ed6f23e310bb3353df2ef6d8ba8f54c6be8daf88`.**
  - Lisans zinciri izinli: Apache-2.0 ← `fastino/gliner2.5-multi-v1` (Apache-2.0) ← `microsoft/mdeberta-v3-base` (MIT).
  - Model kartına göre eğitimde gerçek kişisel veri kullanılmamış; takma adlandırılmış gerçek veri yalnızca değerlendirmede kullanılmış.
- **Etiket kümesi Mahrem'inkidir:** [yönergedeki](../gold-set/labeling-guideline.md) etiketler, modelin Türkçe sorgu adlarıyla.
- **Eğitim verisi altın setten ayrıdır.**
  - Altın seti yazan model ailesi (Gemma) eğitim verisini yazmaz; aynı aile altın setteki skoru şişirir. Eğitim verisi ikinci bir model ailesiyle, aynı üretim hattıyla üretilir.
  - İzinli lisanslı Türkçe NER setleri ve insan onaylı etiketler de girebilir.
  - Eğitim verisi altın setin iki bölümüyle tekilleştirilir ([kompozisyon](../gold-set/composition.md#contamination)).
  - Özel nitelikli kategoriler ve kurum adları ağırlıklıdır.
- **Yapısal tanıyıcılar modelle birlikte çalışır.** Model yapısal etiketleri de bulur, ama ölçüt birlikte çalışan sistemindir.
- **Başarı ölçütü Kapı 2'dir:** altın setin kapalı bölümünde sızıntısız belge oranı en az %80. Ölçüm aday raporuyla aynı yöntemle yapılır.

## Reddedilenler

- **Hazır bileşimle devam etmek** (GLiNER2.5 KVKK TR ve BERTurk KVKK NER birlikte): %65'te kalıyor, iki modelin gecikmesi toplanıyor ve özel nitelikli kategoriler yine zayıf.
- **BERTurk-base'den başlamak:** Hazır PII bilgisi taşımaz; aynı noktaya gelmek için daha çok eğitim verisi gerekir.
- **Sıfırdan bir model eğitmek:** Gereksiz; Türkçe ve KVKK için eğitilmiş izinli bir başlangıç noktası var.

## Sonuç

- **Checkpoint duyarlılığı:** Başlangıç modeli tek tohumla eğitilmiş; kartına göre komşu checkpoint'ler birkaç puan farklı. Bizim ince ayarımız da birkaç checkpoint ve tohumla ölçülür. Seçim yalnızca açık bölüme ve ayrı bir doğrulama kümesine bakılarak yapılır; kapalı bölüm sonda bir kez ölçülür.
- **ONNX:** `mahrem-ner` modeli ONNX Runtime ile CPU'da çalıştıracak. GLiNER2.5'in ONNX'e dönüşümü ve çıktısının PyTorch'la aynı kaldığı doğrulanmalı. Olmazsa çıkarım yolu yeniden düşünülür.
- **Hız:** Başlangıç modeli M1 Pro'da CPU'da belge başına yaklaşık 130 ms sürüyor; yapısal tanıyıcılar 1 ms'nin altında.
- **Aşama:** Hazırlık tamamlandı, v0.5 başladı. Etiketleme iş akışı eğitim verisine dayandığı için v0.5 ile birlikte yürür.

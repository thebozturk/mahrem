# 0019: GLiNER2.5 ONNX Runtime ile çalışır; eğitim bu makinede CPU'da

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

[0018](0018-model-karari-gliner2.5-ince-ayar.md) ince ayarı GLiNER2.5 KVKK TR'den başlatma kararını verdi ve iki riski açık bıraktı:
- `mahrem-ner` modeli ONNX Runtime ile çalıştıracak, ama `gliner2` 2.2.0'da ONNX dışa aktarma yok.
- `gliner2`'nin eğitim kodu yalnızca CUDA ya da CPU kullanıyor; proje sahibinin makinesi M1 Pro.

İkisi de ince ayara yatırım yapmadan önce denendi ([`tools/finetune/`](../../tools/finetune/)).

## Karar

- **Çıkarım: kodlayıcı ve boundary başlığı tek bir ONNX grafiğidir, ONNX Runtime ile çalışır.**
  - Dışa aktarmak için kütüphaneye üç yerel uyarlama gerekir, üçü de sonucu değiştirmez:
    - kararlı sıralamanın (`aten.sort.stable`) ONNX karşılığı yok, `TopK` ile yazılır;
    - EOS durumunu sözcük sayısıyla indeksleyen fonksiyon `cat` ve `where` ile yazılır;
    - aday bütçesi sabit 24'tür. Özgün formül 300 sözcüğe kadar zaten 24 verir.
  - Ön işleme Rust'ta yeniden yazılır: istem, sözcüklere bölme, tokenizer ve indeksler. Çözme de öyle: eşik, örtüşme ve karakter konumu. İkisi de kütüphanenin çıktısıyla karşılaştırmalı test edilir.
  - **Girdi sınırları:** istem ve metin birlikte en çok 512 token, metin en çok 300 sözcük. Uzun metin parçalanır. 31 sözcükten kısa metin maskeli dolguyla tamamlanır.
  - **Doğrulama:** başlangıç modelinde eşiği geçen span'ler PyTorch ile birebir aynı.
    - Açık bölümde 512 token'a sığan belgelerin 660/660'ında, zor örneklerin 82/82'sinde.
    - Olasılıktaki en büyük fark 3,3·10⁻⁵.
- **Eğitim: bu makinede, CPU'da, tam ince ayar.**
  - Ölçüm 30 adımla yapıldı: batch 8, örnek başına yaklaşık 46 sözcük, 4 etiket.
  - Adım başına CPU'da 1,93 sn, LoRA ile CPU'da 1,42 sn, MPS'te 5,16 sn. MPS'i `gliner2` desteklemiyor; yamalanarak denendi.
  - Eğitim verisi sentetik olduğu için gerekirse bulutta GPU'da da eğitilebilir. Altın setin kapalı bölümü hiçbir koşulda dışarı çıkmaz.

## Reddedilenler

- **Modeli Python yan süreciyle ya da Python paketine torch ekleyerek çalıştırmak:** Paket ağırlaşır ve dağıtım zorlaşır; çekirdek bağımlılıksız kalmalı.
- **MPS:** Desteklenmiyor; yamalı denemede CPU'dan 2,7 kat yavaş.
- **LoRA:** CPU'da yalnızca %26 hızlı ve tam ince ayara göre kalite riski taşıyor. Model 287M parametre; tam ince ayar CPU'da yapılabiliyor.

## Sonuç

- **Hız:** ONNX Runtime şu an PyTorch'tan yavaş: açık bölümde belge başına 199 ms'ye karşı 128 ms. Grafik optimizasyonu ve int8 niceleme, ince ayarlı model hazır olunca ölçülür.
- **Boyut:** ONNX dosyası 1,12 GB (fp32), pakete girmez. Sabit sürüm ve özetle indirilmesi ayrı bir karar.
- **Rust bağımlılıkları:** ONNX Runtime bağlaması ve tokenizer, `mahrem-ner`'e eklenirken lisans ve tedarik zinciri açısından ayrıca değerlendirilir (cargo-deny, önceden derlenmiş ikililer).
- **Gerçek adım süresi:** eğitim kümesinde 34 etiket olacağı için adım uzar; ince ayar sırasında ölçülür.
- **Sürüm bağımlılığı:** uyarlamalar `gliner2` 2.2.0'a göre yazıldı. Sürüm değişirse dışa aktarma yeniden doğrulanır.

# 0023: Eğitim verisinin bileşimi

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

[0018](0018-model-karari-gliner2.5-ince-ayar.md) şunları istedi:
- GLiNER2.5 KVKK TR, Mahrem'in etiket kümesiyle sentetik veride ince ayarlanacak;
- eğitim verisi altın setten ayrı olacak;
- özel nitelikli kategoriler ve kurum adları ağırlıklı olacak.

[Aday raporuna](../../reports/candidates-gold-v0/README.md) göre başlangıç modelinin en zayıf etiketleri, açık bölümde yapısal tanıyıcılarla birlikte:

| Etiket | Korunma |
| --- | --- |
| Ceza kaydı | %3 |
| Kıyafet | %23 |
| Genetik | %24 |
| Üyelik | %33 |
| Cinsel hayat | %35 |
| Tarih | %36 |
| Kurum | %39 |

Altın setin değerleri çekirdeğin listelerinden gelir ve bu listeler küçüktür. Örneğin cinsel hayatta 6, kıyafette 8 değer var. Aynı değerlerle eğitilen bir model kapalı bölümdeki değerleri ezberden tanır.

## Karar

Eğitim verisi altın setle aynı hatla üretilir. Girdileri [`docs/training/`](../training/README.md) altındadır.

- **Üretici:** Qwen3.5 9B 8-bit (`mlx-community/Qwen3.5-9B-8bit` @ `16daa4818c54ce5f5436f929d52542eb65bbed9d`, Apache-2.0).
  - Altın seti Gemma yazdı; Qwen başka bir model ailesidir.
  - Qwen'in 3.6, 3.8 ve 4 sürümleri 27B ve üstünde, üretimin yapıldığı 16 GB'lık makineye sığmıyor.
- **Senaryolar:** 240 senaryo, metin türü başına 30. Altın sette 82 var. Altın setin senaryoları kullanılmaz.
- **Etiket ağırlıkları:** Log dışındaki metin türlerinde zayıf etiketler ağırlıklıdır ([dosya](../training/weights-train-v1.toml)).
  - Özel nitelikli kategorilerin payı %23'ten %39'a, kurumun payı %6'dan %9'a çıkar. Tarih ve MAC adresi de artar.
  - Kişi zaten %96 korunuyor; payı 14'ten 8'e iner.
- **Değerler:** Altın setin listeleriyle örtüşmeyen ayrı listeler kullanılır.
  - Kapsam: özel nitelikli kategoriler (biyometrik hariç), üyelik, kurum ve kişi adları.
  - Biyometrik değerler, adresler ve yapısal numaralar çekirdeğin rastgele üreticilerinden gelir.
  - Örtüşmeyi bir test denetler.
- **Miktar:**
  - Hedef 6.000 kabul edilmiş belgedir. Qwen'in model seçimi denemesindeki %32 ret oranıyla plan 8.800 örnektir.
  - Önce aynı girdilerle 50 örneklik bir pilot çalışır. Ret %40'ı geçerse ya da özel nitelikli etiketler retlerde yoğunlaşırsa üretici aynı ailenin 4-bit sürümüne geçer.
- **Doğrulama kümesi:** belgelerin %10'u, senaryo grubuyla ayrılır. Aynı senaryodan çıkan belgeler ya eğitime ya doğrulamaya düşer.
  - Bölme metin türüne göre katmanlıdır (`build --stratify`): her türün senaryo gruplarının %10'u doğrulamaya düşer. Bu madde üretimden sonra eklendi; gruplar tek tek bölününce müşteri hizmetlerinin 30 grubunun hiçbiri doğrulamaya düşmemişti.
- **Tekilleştirme:** Eğitim verisi altın setin açık ve kapalı bölümüyle ve zor örneklerle karşılaştırılır.
  - Karşılaştırmada değerler etiket adıyla değiştirilir. Birebir ya da yakın kopyalar atılır (beşer sözcüklük dizilerde benzerlik ≥ 0,7).
  - `build` raporu kaynağa ve türe göre yalnızca sayı yazar. Kapalı bölümün kimlikleri ve metni rapora girmez.

## Reddedilenler

- **Altın setin değer listeleriyle eğitmek:** Model kapalı bölümdeki değerleri ezberden tanır; Kapı 2 ölçümü anlamını yitirir.
- **Metinleri Gemma'ya yazdırmak:** Model, altın seti yazan modelin üslubunu öğrenir ve altın setteki skor şişer.
- **Dış Türkçe NER setlerini v1'e katmak:** Etiket kümeleri ve sınırları Mahrem'in yönergesine uymuyor; uyarlamak ayrı bir iş. Sentetik veri yetmezse v2'de değerlendirilir.

## Sonuç

- **Temkinli ölçüm:** Ölçülen model altın setin değerlerini, yani en yaygın inanç ve etnik köken adlarını, eğitimde hiç görmez. Bu yüzden Kapı 2 sayısı, modelin görmediği değerlere ne kadar genellediğini ölçer ve temkinli çıkar.
- **Yayınlanacak model:** Yayınlanacak modelde iki listenin birleştirilip birleştirilmeyeceği, ağırlıkların yayınıyla ilgili kararla birlikte verilir.
- **Kalan örtüşmeler:**
  - Belirsiz ad zor durumu (`ambiguous_name`) adını çekirdeğin 21 adlık listesinden alır.
  - Adreslerdeki il, ilçe ve sokak adları ile kişi adlı caddeler çekirdeğin listelerinden gelir. Ama adresler bu parçaların rastgele birleşimidir.
- **Testin sınırı:** Senaryo ayrımı sözcük benzerliğiyle denetlenir. Anlamca yakın ama farklı sözcüklerle yazılmış bir senaryo yakalanmaz; senaryolar bu gözle yazıldı.

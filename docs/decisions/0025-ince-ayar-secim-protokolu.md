# 0025: İnce ayarda seçim protokolü

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

İnce ayarlı model birkaç tohum ve checkpoint'le eğitilecek ([0018](0018-model-karari-gliner2.5-ince-ayar.md)). Aralarından seçim yapılırken bakılan her küme, o kümedeki skoru iyimser yapar. Kapı 2 altın setin kapalı bölümünde ölçülür. Kapalı bölüm seçimde kullanılırsa sayı, yapılması gereken işi değil, seçimin şansını gösterir.

Başlangıç modelinin yazarları, uzun eğitimin sentetik veriyi üreten modele fazla uyduğunu ve gerçek belgelerde puan kaybettirdiğini yazıyor. Bizde eğitim verisini Qwen, altın seti Gemma yazdı.

Bu protokol, eğitimden ve sonuçları görmeden önce yazıldı.

## Karar

- **Eğitim:** CPU'da tam ince ayar ([0022](0022-gliner2.5-onnx-ve-egitim-ortami.md)).
  - Ayarlar, başlangıç modelinin kartındaki gibi:
    - öğrenme oranı kodlayıcıda 1e-5, başlıklarda 5e-4;
    - ağırlık azaltma 0,01;
    - 20 adım ısınma, sonra sabit.
  - Batch 8, fp32.
  - Üç tohum: 1, 2, 3. Her tohum en çok 3 epoch.
  - 250 adımda bir checkpoint.
- **Seçim ölçütü:** altın setin açık bölümünde, yapısal tanıyıcılarla birlikte, bütün etiketlerde sızıntısız belge oranı.
  - Açık bölümü başka bir model ailesi yazdı. Bu yüzden ölçüt, modelin eğitim verisini yazan modelin üslubuna ne kadar bağlandığını da gösterir.
- **Kısıt:** açık bölümde yanlış alarm oranı en çok %10. Başlangıç modelinde bu oran %6,6.
- **Eşit sonuç:** doğrulama kümesinde sızıntısız belge oranı yüksek olan seçilir.
- **Eşik:** {0,3, 0,4, 0,5} arasından, yine açık bölümde seçilir.
- **Ölçüm yöntemi:** [aday raporundaki](../../reports/candidates-gold-v0/README.md) gibi.
  - 600 karakterlik parçalar kullanılır, çıktı yapısal tanıyıcılarla birleştirilir, skoru `mahrem-bench score` hesaplar.
  - Sorgu adları [0024](0024-gliner-sorgu-adlari.md)'teki gibi.
  - Aşağıdaki üç madde, [0027](0027-kaliba-dayali-taniyicilar.md) ve [0031](0031-gizli-bilgiler.md)'den sonra, eğitimden önce eklendi:
    - **Tanıyıcılar:** "Yapısal tanıyıcılar", ölçüm anındaki çekirdektir: `mahrem-bench predict`'in çalıştırdığı yapısal, kalıba dayalı ve gizli bilgi tanıyıcıları. Başlangıç modelinin aynı çekirdekle ve aynı sorgu adlarıyla açık bölümdeki skoru taban olarak raporlanır.
    - **Eşik:** Seçilen eşik yalnızca modelin tahminlerine uygulanır; çekirdeğin tahminleri kendi 0,5 eşiğiyle kalır.
    - **Hizalama:** gliner2 eğitimde değerleri metinde sözcük olarak arar. Bir sözcüğün içinde kalan span (bitişik ek: `diyabeti`) içinde bulunduğu sözcüğe genişletilir. Genişletilen span'lerin sayısı raporlanır.
- **ONNX:** Seçilen model ONNX'e aktarılır. Eşiği geçen span'lerin PyTorch ile aynı olduğu açık bölümde ve zor örneklerde doğrulanır.
- **Kapalı bölüm:** ONNX doğrulamasından sonra, yalnızca seçilen tek modelle, bir kez ölçülür.
  - Sonucuna bakılarak checkpoint, tohum ya da eşik değiştirilmez.
  - Sonuç Kapı 2'nin altında kalırsa yeni bir eğitim turu açılabilir. Turun kapalı ölçümü ayrı sayılır.
- **Raporda kapalı bölümün kaçıncı kez ölçüldüğü yazılır.** v0'da önceki ölçümler:
  1. yapısal tanıyıcılar;
  2. yapısal düzeltmeler;
  3. aday modeller.

  İnce ayar 4. ölçümdür.

## Reddedilenler

- **Seçimi yalnızca doğrulama kümesiyle yapmak:** Doğrulama kümesini de eğitim verisini yazan model yazdı. Modelin o üsluba fazla uyduğu checkpoint'ler burada iyi görünür.
- **Seçimde kapalı bölüme bakmak:** Kapı 2'nin sayısı anlamını yitirir.
- **Daha geniş ayar taraması:** Açık bölüm 681 belge. Seçenek arttıkça açık skor iyimserleşir ve tarama bu makinede eğitimi çoğaltır.

## Sonuç

- **Açık bölümün skoru iyimserdir.** Seçim orada yapıldı. Raporda bu not edilir; Kapı 2 için tek sayı kapalı bölümdür.
- **Saklanan checkpoint'ler:** her checkpoint 1,1 GB. Skorları saklanır; yalnızca her tohumun en iyi iki checkpoint'i tutulur.

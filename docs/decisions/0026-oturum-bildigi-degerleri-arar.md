# 0026: Oturum bildiği değerleri her mesajda arar

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

Bir değer yalnızca verilen ya da bulunan span'de maskeleniyordu. NER bir adı ilk mesajda bulup sonraki mesajda ya da aynı mesajın başka bir yerinde kaçırırsa, oturumun zaten bildiği ad açıkta kalıyordu. Kayıt numarası, plaka ve seri numarası gibi değerler [0019](0019-etiket-bicimi-ve-numaralandirma.md)'da metin olarak karşılaştırılıyordu. Bu yüzden `34 ABC 123` ile `34abc123` iki ayrı değer sayılıyordu.

## Karar

- **Oturum, eşlemesindeki değerleri ve o mesajda bulunan değerleri metinde yeniden arar.** Bulunan değer aynı yer tutucuyu alır. Kaçış girdileri aranmaz.
- **Karşılaştırma 0019'un anahtarıyla yapılır.** SGK no, MERSİS, kayıt no, pasaport, ehliyet, seri no ve plaka da numara anahtarına geçer: yalnızca harf ve rakamlar, büyük harf, `i`/`ı`/`İ`/`I` aynı. Tarih ve IP metin olarak kalır, çünkü rakamlara indirilince ayrı değerler birleşir (`1.2.2024` ile `12.2024`).
- **Numaralar öbek sınırında aranır.** Metin, boşluk, `-`, `.`, `/` ve parantezle ayrılmış harf-rakam öbeklerine bölünür. Öbekte başlayıp öbekte biten her dizi anahtarla karşılaştırılır.
- **Öteki değerler Türkçe küçük harfle ve sözcük sınırında aranır.** Ek dışarıda kalır (`AYŞE'nin`). Büyük-küçük harf ayrımı yapılmaz.
- **Yaş aranmaz.** 3 karakterden kısa metin değerleri ve 5 karakterden kısa numaralar da aranmaz.
- **Çakışmada en uzun aralık kalır.** Uzunluk eşitse önce verilen span, sonra bilinen değer, sonra yapısal tespit gelir.
- **Arama bağımlılıksızdır:** metin değerleri `str::match_indices` ile, numaralar küme aramasıyla bulunur. Çekirdek bağımlılıksız kalır.

## Reddedilenler

- **aho-corasick:** Çekirdeğin ilk bağımlılığı olurdu. Bir oturumda arama süresi, metin uzunluğu ile bilinen değer sayısının çarpımıyla büyüyor; sohbet boyutunda bu önemsiz. Ölçümde darboğaz çıkarsa arama tek yerde durduğu için değiştirilebilir.
- **Tek sözcüklük adlarda küçük harfli geçişi eşlememek:** Zor örneklerdeki iki yanlış maskelemeyi düzeltirdi. Ama ad küçük harfle yazılır ve NER de kaçırırsa ad açıkta kalırdı. Gizlilik önce gelir.
- **Adları ASCII'ye indirip karşılaştırmak (`Ayse` = `Ayşe`):** 0019'da reddedildi.

## Sonuç

Geliştirme ölçümünde her değerin yalnızca ilk geçişi span olarak verildi.

- **Açık bölüm:** Sonraki 266 geçişin 264'ü maskelendi; önceden 41'i maskeleniyordu. Kaçan 2'si yaş. Altın sette olmayan maskeleme yok.
- **Zor örnekler:** 2 yanlış maskeleme var. "Umut" bilinirken "umut hep var", "Bahar" bilinirken "bahar gelince" maskelendi. Sözcük olan bir ad kişi olarak maskelendiyse, sözcük her yazımda maskelenir. Bunun bedeli gizlilikte değil, yanıt kalitesindedir.
- **restore-v0 değişmedi:** 535/539.

# 0015: Altın set v0'da elle yazılmış belge yoktur

Durum: kabul edildi
Tarih: 2026-12-06

## Bağlam

[Kompozisyon](../gold-set/composition.md) her bölümde en az %10 elle yazılmış belge istiyordu, çünkü üretilmiş metnin kendine özgü kalıpları var. v0'ın LLM bölümü 1.284 belge çıkardı: açık bölümde 681, kapalıda 603. %10 için açıkta en az 76, kapalıda en az 67 elle yazılmış belge gerekiyor. Belgeler bölümlere tek tek rastgele düştüğü için toplam 180 civarı yazmak gerekiyor. Proje sahibi bu kadar metni yazamıyor.

Metin türü sapmaları da var: müşteri hizmetleri açıkta %22, kapalıda %37,5 (hedef %25–35); kapalıda Form %4,6 (hedef en az %5) ve Log %1,8 (hedef en az %3). Bölme senaryo grubuyla yapıldığı için aynı senaryolardan yapılacak ek üretim bu oranları değiştirmez. Kapalıdaki üç sapmayı elle yazılmış belgeler kapatacaktı.

## Karar

- **v0'da elle yazılmış belge yoktur.** `composition-v0.json`'da `min_handwritten_share` 0'dır.
- **Dört metin türü sapması kabul edilir** ve sürüm raporunda gerekçesiyle yazılır.
- **v1'de pay en az %10'a döner.**

## Reddedilenler

- **Metinleri Claude'a yazdırmak:** Claude'un metni de LLM metnidir; `handwritten` diye işaretlemek kaynak bilgisini yanlış yapar ([0006](0006-acik-veri-setleri.md)). Belgelerin yarısı kapalı bölüme düşer, kapalı bölümün metni ise dış bir servisten gelemez ([0007](0007-altin-set-kompozisyonu.md)).
- **İnternetten metin toplamak:** Gerçek insanların yazısıdır; gerçek kişisel veri ve izini taşır. Açık bölümün CC BY 4.0 lisansıyla da uyuşmayabilir.
- **Payı %5'e indirmek:** Yine 90 civarı belge ister. Proje sahibinin seçimi değil.

## Sonuç

v0'ın iki bölümü de yalnızca yerel LLM'in yazdığı metinden oluşur. v0 ile alınan model kararı, LLM üslubundaki metne dayanır. Gerçek kullanıcıların kısaltmaları, yazım hataları ve karışık üslubu zor durumlarla kısmen temsil edilir. Karar sonuçlar görüldükten sonra verildi, ama gerekçesi yazma kapasitesidir; bölme tohumu ve bölme değişmez.

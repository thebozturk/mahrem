# 0019: Yer tutucu biçimi `<AD_n>`; numara etiket başına, aynı değer aynı numara

Durum: kabul edildi; karşılaştırma anahtarını [0026](0026-oturum-bildigi-degerleri-arar.md) genişletti
Tarih: 2026-12-07

## Bağlam

Maskeli metni okuyan LLM, değerin türünü ve aynı kişinin ikinci kez geçtiğini bilmeli; yoksa yanıtın kalitesi düşer. FR-06 aynı değerin sohbet boyunca aynı etiketi almasını ister. Aynı değer farklı yazılabilir: `0555 000 00 40` ile `+90 555 000 00 40`, `AYSE@EXAMPLE.COM` ile `ayse@example.com`.

## Karar

- **Biçim `<AD_n>`.** `AD` etiketin Türkçe placeholder adıdır ([0003](0003-etiket-kimlikleri.md)): `<KİŞİ_1>`, `<E_POSTA_1>`. Açılı parantez ve alt çizgi sabittir.
- **Numara etiket başınadır**, 1'den başlar ve değerin oturumda ilk görüldüğü sırayı izler: `<KİŞİ_1>`, `<KİŞİ_2>`, `<TELEFON_1>`.
- **Aynı değer aynı numarayı alır.** Karşılaştırma anahtarı:
  - TCKN, YKN, VKN ve kart için rakamlar;
  - telefonda `90` ya da `0` öneki atılmış rakamlar;
  - IBAN'da büyük harfli harf ve rakamlar;
  - e-postada küçük harf (`İ`, `I`, `ı` → `i`);
  - geri kalanında Türkçe küçük harf ve tek boşluk.
- **Yazıyla yazılmış numaralar metin olarak karşılaştırılır.** Rakama çevrilmez.
- **Geri yerleştirmede değerin ilk görülen yazımı kullanılır.**

## Reddedilenler

- **Rastgele kimlik (`<KİŞİ_a8f3>`):** LLM kaç kişi olduğunu ve sırasını izleyemez. Bozulmaya daha açıktır, insan okuyamaz.
- **Bütün etiketlerde tek sayaç (`<KİŞİ_1>`, `<TELEFON_2>`):** Numara bilgi taşımaz, LLM'in "ikinci kişi" çıkarımını zorlaştırır.
- **Adlarda ASCII'ye indirerek karşılaştırmak (`Ayse` = `Ayşe`):** İki farklı kişiyi birleştirebilir. Yanlış kişiye yanlış değer yazmak, iki numara vermekten kötüdür.
- **Yazıyla yazılmış numarayı rakama çevirip karşılaştırmak:** Nadirdir ve okuma hatası iki değeri birleştirir.

## Sonuç

Biçimi farklı aynı değerler tek yer tutucu alır. Geri yerleştirmede ilk yazım döner, yani `+90 555 …` yerine `0555 …` yazılabilir. Numaralar metindeki varlık sayısını ve sırasını LLM'e gösterir. Politika dosyası placeholder adlarını değiştirebilir; numaralandırma değişmez.

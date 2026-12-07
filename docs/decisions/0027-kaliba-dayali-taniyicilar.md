# 0027: Kalıba dayalı tanıyıcılar da elle yazılmış tarayıcıyla

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

v0.5'te beş yeni veri türü bulunmalı: plaka, pasaport, IP, MAC ve cihaz seri numarası. Altın setin açık bölümünde bu etiketlerin 212 span'i var; hiçbiri korunmuyordu.

[0011](0011-yapisal-tarayici.md), kalıba dayalı tanıyıcılar gelince `regex` crate'inin ve PRD'deki bildirimsel (TOML) tanıyıcı biçiminin ekleneceğini söylüyordu. Çekirdeğin çalışma zamanı bağımlılığı yok ([mimari](../architecture.md)).

## Karar

- **Aynı tarayıcı yaklaşımı, iki yeni modül:**
  - `network`: Metin boşluk ve noktalamayla parçalara ayrılır. Her parça bütünüyle bir adres olarak okunur: IPv4, IPv6 ya da MAC. Port, CIDR ve sondaki noktalama span'e girmez.
  - `codes`: Plaka, pasaport ve seri numarası her başlangıç konumunda denenir. Bir sözcüğün ya da kodun içinde başlayan kod denenmez.
  - IMEI rakam dizileriyle birlikte taranır: 15 hane, Luhn.
- **Kurallar gerçek biçimlerden yazılır, veri setinin üreticisinden değil:**
  - **Plaka:** il kodu 01–81 ve 1–3 harf. Rakam sayısı harf sayısına bağlı: 1 harfle 4–5, 2 harfle 3–4, 3 harfle 2–3. Q, W, X ve Türkçeye özgü harfler olmaz.
  - **Pasaport:** Türk biçimi `U` ve 8 hane; bağlamsız 0,6 alır. Başka biçimler (1–2 harf, 6–9 hane) yalnızca bağlamla bulunur.
  - **IPv4:** dört oktet, her biri 0–255, baştaki sıfır yok.
  - **IPv6:** sekiz grup ya da tek bir `::`. `::` ile yazılanda en az bir grup 3 haneli olmalı; böylece saat (`10:05:10`) ve `std::fmt` elenir.
  - **MAC:** altı onaltılık çift, hep `:` ya da hep `-` ile; ya da noktalı `0000.5e00.5301`.
- **Bağlam:**
  - **Seri numarası biçimle ayrılmaz:** sipariş, kargo ve ürün kodlarına benzer. Bu yüzden yalnızca bağlamla bulunur: *seri*, *cihaz*, *IMEI*, büyük harfli `SN` ya da `S/N`. `sn` kökü alınmadı, çünkü "Sn." Sayın'ın kısaltmasıdır.
  - **Seri numarası ve pasaportta bağlam bir sonraki değerde durur:** "Seri: X, Kayıt: Y" metninde Y seri numarası sayılmaz.
  - **Bağlamsız IMEI:** yalnızca yaygın önekler (01, 35, 86, 99) bulunur. Rastgele 15 haneli sayıların onda biri Luhn'dan geçer.
  - **Bağlamsız plaka:** büyük harf ister. Harf kısmı bir birim olamaz: GB, KM, TL ("16 GB 512").
  - **Bağlamsız IPv4:**
    - Hemen önünde *sürüm*, *versiyon*, *bölüm* ya da *madde* varsa sayılmaz.
    - Bütün oktetleri tek haneliyse (`1.2.3.4`) eşiğin altında kalır (0,3).
- **Kapı 1'in kapsamı değişmez:** `structural` kapsamı eski altı veridir ([0012](0012-benchmark-metrikleri.md)). Yeni tanıyıcılardan sonra açık bölümde ve zor örneklerde bu kapsamın sonucu sayısı sayısına aynıdır.

## Reddedilenler

- **`regex` crate'i ve TOML tanıyıcıları (şimdilik):**
  - Beş tanıyıcının hiçbiri tek bir kalıpla bitmiyor. Her biri ayrıca şunlardan birini istiyor: oktet aralığı, il kodu, harf sayısına göre rakam sayısı, Luhn, bağlam, bir sonraki değerde duran bağlam. Kalıp yalnızca aday bulur, doğrulama yine kodla yapılır.
  - Çekirdeğe ilk çalışma zamanı bağımlılığı girerdi.
  - Bildirimsel biçim, kullanıcının kendi tanıyıcısını eklemesi için anlamlı. Bu ihtiyaç doğduğunda yeniden ele alınır.
- **Bağlamsız seri numarası:** Sipariş, kargo ve ürün kodları da maskelenirdi. Açık bölümde bağlamsız yazılmış 2 seri numarası kaçıyor.
- **API anahtarı bu karara dahil değil:** Sağlayıcı önekleri ve rastgelelik ölçüsü ayrı bir iş. ROADMAP'te açık kalır.

## Sonuç

- Açık bölümde beş etiketin korunması %0'dan %93,6–100'e çıktı. Bütün etiketlerde sızıntısız belge oranı %11,1'den %15,4'e çıktı ([rapor](../../reports/gold-v0-patterns/README.md)).
- Fazla tahminlerin çoğu altın setteki boşluklar: altın seti yazan model 192.168.1.1 gibi değerleri yer tutucu kullanmadan metne yazmış, bu yüzden bu değerler etiket almamış.
- Açık bölümün değerlerini projenin kendi üreticisi yazdı. Pasaportların hepsi `U` ile, IMEI'lerin hepsi 35 ile başlıyor. Bu yüzden sayılar bir geliştirme ölçümüdür. Kapalı bölümde henüz ölçülmedi.
- [0011](0011-yapisal-tarayici.md)'in "kalıba dayalı tanıyıcılarla regex gelir" beklentisi bu kararla ertelendi.

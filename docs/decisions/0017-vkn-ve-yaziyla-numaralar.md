# 0017: Bağlamsız VKN varsayılan eşikte bulunur; yazıyla yazılmış numaralar v0.1'de

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

[0011](0011-yapisal-tarayici.md) iki şeyi dışarıda bırakmıştı:
- Bağlamsız VKN 0,4 alıyor ve varsayılan eşiğin (0,5) altında kalıyordu, çünkü sipariş ve müşteri numaraları da maskelenirdi.
- Yazıyla yazılmış numaralar v0.5'e ertelenmişti.

[İlk açık rapor](../../reports/gold-v0-structural/README.md) altın set v0'ın açık bölümünde yapısal korunmayı %94,4 ölçtü; Kapı 1 %99 istiyor. Açık bölümde kaçan 28 span'in 13'ü bağlamsız VKN'ydi, 5'i yazıyla yazılmış telefondu. Zor örneklerde kaçan iki span'in ikisi de yazıyla yazılmıştı. Yazıyla yazılmış numaralar yapısal span'lerin yaklaşık %1'i; bunlar kalırsa geri kalan her şey kusursuz olsa bile %99 sınırda kalır.

## Karar

- **Bağlamsız VKN 0,5 alır**, varsayılan eşikte bulunur. Bağlamla 0,95 olarak kalır.
  - Maskeleme geri çevrilebilir: yanlışlıkla maskelenen bir sipariş numarası yanıtta gerçek değerine döner. Kaçan bir VKN ise geri alınamaz.
  - Müşteri numaraları yönergede zaten kişisel veridir (`ACCOUNT_ID`). [0012](0012-benchmark-metrikleri.md)'ye göre başka etiketle maskelenen veri sızmış sayılmaz.
- **Tarihle başlayan dizi numara sayılmaz.** `2024-05-01 01:00` on haneye ulaşır ve yaklaşık onda biri VKN checksum'ından geçer; log'larda VKN yanlış alarmı olurdu.
- **Yazıyla yazılmış numaralar v0.1'de tanınır.** Sayı sözcükleri 0–999 gruplarına okunur ve rakamlarla aynı denetimlerden geçer. Çekirdekte bağımlılıksız küçük bir modüldür (`detect/spelled.rs`). "bin" ve "milyon" okunmaz.

## Reddedilenler

- **VKN bağlam sözcüklerini genişletmek** ("numara", "bilgi", "kimlik"): Açık bölümdeki metinlere göre ayarlanmış olurdu ve sipariş numaralarında da tutardı; bağlamsız VKN'nin çoğunu yine kaçırırdı.
- **Yazıyla yazılmış numaraları v0.5'te NER katmanıyla çözmek:** Kural tabanlı okuma yeterli ve deterministik. Kapı 1 onsuz ölçülebilir değil.

## Sonuç

Bağlamsız 10 haneli sayıların yaklaşık onda biri VKN olarak maskelenir; çoğu müşteri ya da hesap numarasıdır. Kurallar altın setin açık bölümüne bakılarak yazıldı; kapalı bölüm bir kez, en sonda ölçüldü.

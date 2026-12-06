# 0016: Sahte e-posta adresleri yalnızca `example.com` alan adındadır

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

[0010](0010-sahte-deger-ureticileri.md) değerlerin rastgele olduğunu, bir değerin gerçek bir kişiye denk gelmesini tesadüf saydı. Üretici e-posta adresini addan türetip gerçek sağlayıcıların alan adlarına (`gmail.com`, `outlook.com` …) yazıyordu. `ad.soyad@sağlayıcı` biçimindeki bir adres büyük olasılıkla birine aittir.

Altın set v0'ın açık bölümü herkese açık yayımlanacaktı. 681 belgenin 139'unda bir iletişim ya da kimlik numarası, sağlık, cinsel hayat ya da ceza kaydı gibi özel nitelikli bir veriyle aynı metinde geçiyordu. [Açık veri setleri](../../datasets/README.md) e-posta adreslerinin `example.com` gibi alan adlarında olduğunu söylüyor.

## Karar

- **Üretilen e-posta adreslerinin alan adı hep `example.com`'dur** (RFC 2606). Yerel kısım eskisi gibi addan türer.
- **Telefon, kimlik ve kart numaraları gerçekçi kalır.** Rastgeledirler, bir adla ilişkilendirilmezler; gerçek bir numaraya denk gelmeleri 0010'daki gibi tesadüftür.
- **Altın set v0 aynı plan ve bölme tohumuyla yeniden üretilir.** Yayımlanan tohum özetleri geçerli kalır; önceki `build`'in kapalı bölüm özeti geçersizdir.

## Reddedilenler

- **Bütün değerleri ayrılmış aralıklara ve belli kalıplara çekmek** (test kart numaraları, RFC 5737 IP'leri, kalıplı kimlik numaraları): Değerlerin çeşitliliği ve gerçekçiliği düşer, ölçüm gerçek kullanımdan uzaklaşır.
- **Seti olduğu gibi yayımlamak:** Gerçek bir adres özel nitelikli bir veriyle yan yana, açık lisansla yayımlanabilirdi.

## Sonuç

Tanıyıcılar e-postayı tek bir alan adında görür; alan adının çeşitliliği ölçülmez. Sahte veri operatörü de `example.com` adresleri üretir.

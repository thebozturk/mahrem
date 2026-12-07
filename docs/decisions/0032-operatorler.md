# 0032: Operatörler: kısmi maske ve anahtarlı hash

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

ROADMAP'in v0.5 maddesi dört operatör istiyor: etiket (`<KİŞİ_1>`), kısmi maske, anahtarlı hash ve Türkçe sahte veri. Bugüne kadar tek operatör yer tutucuydu. [0029](0029-on-ayarlar-ve-deger-listeleri.md), `log-temizleme`'nin anahtarlı hash'e geçeceğini; [0030](0030-politika-dosyasi.md), operatör gelince kurala geriye uyumlu bir `operator` alanı ekleneceğini söylüyordu. Bu kayıt ilk üç operatörü kapsar; sahte veri ayrı bir işte gelecek. Üç kararı proje sahibi onayladı: HMAC'in kaynağı, anahtarın verilişi ve `log-temizleme`.

## Karar

- **Operatör kuralın bir alanıdır:** `etiket` (varsayılan), `kısmi`, `hash`. `sahte` adı ayrıldı; kullanılırsa "henüz yok" hatası verir.
  - `etiket`'ten başkası yalnızca `maskele` eylemiyle kullanılır. Bantta maskelenen `engelle` değeri yer tutucu alır.
  - Kuralda yazılmayan operatör, eylem `maskele` ise varsayılan kuraldan gelir, değilse `etiket` olur. `log-temizleme`'de `IP_ADDRESS: uyar` yazmak böylece hata vermez.
- **`kısmi` etikete göre sabit:** Telefon, TCKN, YKN ve VKN'de son 2 rakam; kartta son 4; IBAN'da ülke kodu ve son 4; e-postada ilk harf ve alan adı (`a***@example.com`); kayıt, SGK, MERSİS, ehliyet, pasaport, seri numarası ve plakada son 2 harf ya da rakam görünür.
  - Ayraçlar yerinde kalır, gizlenen her harf ve rakam `*` olur. Değerin yarısından fazlası hiçbir zaman görünmez. Yazıyla yazılmış numara `***` olur.
  - Öteki etiketlerde (ad, adres, kurum, tarih, yaş, IP, MAC, gizli bilgi, m.6) kısmi maske yoktur; politika kurulurken hata verir.
- **`hash`:** HMAC-SHA256; girdi `mahrem/hash/1`, etiket kimliği ve değerin karşılaştırma anahtarı ([0019](0019-etiket-bicimi-ve-numaralandirma.md)), aralarında sıfır bayt. Çıktının ilk 12 onaltılık hanesi `<TCKN_h3f9a2c1b4e7d>` biçiminde yazılır.
  - Aynı anahtarla aynı değer her oturumda aynı hash'i alır; loglar değer açılmadan birleştirilir.
  - Numaradan önceki `h`, ayrıştırıcının hash'i yer tutucu sanmasını önler: hash geri yerleştirilmez, girdide kaçışa da girmez.
- **Anahtar zorunlu ve en az 16 bayt.** Rust'ta `SessionOptions`, Python'da `session(hash_key=…)` ile verilir. Verilmezse ve politika `hash` kullanıyorsa Python paketi `MAHREM_HASH_KEY` ortam değişkenini okur. Çekirdek ortam değişkeni okumaz.
  - Anahtar politika dosyasına yazılmaz: dosya paylaşılır ve commit'lenir, anahtar gizlidir.
  - Anahtarsız hash yok. Anahtar eksikse oturum açılırken hata verir; ilk mesajda değil.
- **Geri çevrilmeyen değerler de hatırlanır:** `kısmi` ya da `hash` ile maskelenen değer sonraki mesajlarda aranır ([0026](0026-oturum-bildigi-degerleri-arar.md)) ve aynı çıktıyı alır. Numara almaz.
- **`log-temizleme` `hash`'e geçti** ve anahtar ister. 0.2.0 henüz yayımlanmadığı için bu kırıcı değişiklik kabul edildi.
- **HMAC RustCrypto'nun `hmac` ve `sha2` crate'lerinden gelir.** Bunlar çekirdeğin ilk çalışma zamanı bağımlılıkları: çekirdek artık bağımlılıksız değil. `sha2` workspace'te zaten vardı; `hmac` iki küçük yardımcı crate getiriyor (`ctutils`, `cmov`). Hepsinin lisansı MIT ya da Apache-2.0; `make deny` geçiyor.
- **API:** `Session::with_policy` ve `Session::with_options` `Result` döndürür; `Replacement`'a `operator` alanı geldi. 0.2.0 yayımlanmadığı için bu da kabul edildi.

## Reddedilenler

- **HMAC'i elle yazmak:** Kriptografiyi elle yazmak hata riski taşır. Bağımlılıksızlık bu riske değmez.
- **Anahtarı politika dosyasına koymak:** Dosya gizli değildir.
- **Anahtarsız hash** (düz SHA-256): TCKN ve telefon gibi küçük uzaylı değerler sözlük saldırısıyla saniyeler içinde geri bulunur.
- **Anahtar yoksa her oturuma rastgele anahtar üretmek:** Oturumlar arasında aynı değer farklı hash alır; logları birleştirmek, yani hash'in amacı, kaybolur.
- **Yapılandırılabilir kısmi maske** (kaç hane görüneceğini politika seçer): Biçimi sabit tutmak conformance setini ve dili basit tutar. İhtiyaç çıkarsa geriye uyumlu bir alanla eklenebilir.
- **Kısmi maskede yerel kısmın uzunluğunu korumak** (`a**@example.com`): Uzunluk da bir ipucudur.
- **Tam hash** (64 hane): LLM'e giden metni uzatır. 48 bitte bir milyon farklı değerde çakışma olasılığı yaklaşık %0,2.

## Sonuç

- Yapısal tespit değişmedi; geri yerleştirme seti 535/539'da kaldı.
- `conformance/operators.jsonl`'da 14 vaka var. Hash'ler çekirdekten bağımsız olarak Python'un `hmac` modülüyle hesaplandı ve çekirdeğin çıktısıyla aynı.
- Anahtarı bilen kısa değerleri deneyerek bulabilir: 4 haneli bir PIN en çok 10.000 denemede bulunur. Anahtar değerler kadar gizli tutulmalı.
- ROADMAP maddesi sahte veri operatörüne kadar açık kalır.

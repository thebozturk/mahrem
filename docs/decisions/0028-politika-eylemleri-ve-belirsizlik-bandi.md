# 0028: Politika eylemleri ve belirsizlik bandı

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

Oturum her tespiti maskeliyordu. Tek ayar yapısal eşikti (`min_score`, 0,5). Bazı veriler için maskelemek yetmez: kullanıcı ya da kurum o verinin LLM'e hiç gitmemesini isteyebilir. Bazı veriler için de maskelemek gereksizdir.

İki soru açıktı:

- **E1:** Bir tespit için hangi eylemler var, eylem neye bağlanır?
- **E2:** Eşiğin biraz altında kalan tespite ne olur?

Bu kararları proje sahibi verdi. Politika dosyası (YAML), değer listeleri ve öteki ön ayarlar sonraki işe kaldı.

## Karar

- **Dört eylem var:**
  - `maskele`: değerin yerine yer tutucu girer. Bugünkü davranış budur.
  - `engelle`: mesaj LLM'e gitmez. Oturum hata döndürür: Rust'ta `Err(Blocked)`, Python'da `mahrem.BlockedError`. Hata etiketleri ve konumları taşır, değerleri taşımaz.
  - `uyar`: değer metinde kalır ve `Masked.warnings`'e yazılır.
  - `izin`: değer metinde kalır, hiçbir yerde görünmez.
  - `yerel-yönlendir` adı ayrılmıştır. Kullanılırsa "henüz yok" hatası verir, "bilinmeyen eylem" hatası vermez. Eylem sonradan eklenince şema kırılmaz.
- **Eylem etikete bağlanır:**
  - Kuralı yazılmayan etiket, politikanın varsayılan kuralını alır.
  - Bir mesajda en katı eylem kazanır: engelle > maskele > uyar > izin.
  - Çakışan iki tespitte de önce eylem karşılaştırılır, uzunluk sonra gelir. Böylece engelle eylemli bir değeri, onu içine alan daha uzun bir maskele tespiti örtemez.
- **Engelleme fail-closed'dur ve mesajı bölmez:**
  - Engellenen mesaj oturumu değiştirmez: yer tutucu atanmaz, bilinen değerlere bir şey eklenmez.
  - Kısmen maskelenmiş metin dönmez. Çağıran hatayı yakalamadan metni gönderemez.
- **Politika kaynağa bakmaz:**
  - Verilen span'ler de politikaya uyar: `mask_with`'e verilen bir span'in etiketi engelle eylemliyse mesaj engellenir.
  - Verilen span hiçbir zaman belirsiz sayılmaz.
- **Bilinen değerler:**
  - Oturumun bildiği bir değer daha önce maskelenmiştir. Sonraki geçişleri de maskelenir ([0026](0026-oturum-bildigi-degerleri-arar.md)).
  - Uyar ya da izin eylemli değerler maskelenmediği için oturum onları aramaz.
- **Kaçış bozulmaz ([0021](0021-bozuk-etiket-ve-kacis.md)):** Uyar ya da izin eylemli bir değerin içinde yer tutucu biçimli metin varsa, o metin yine kaçışa girer. Değer metinde kaldığı için, kaçış olmasa içindeki yer tutucu geri yerleştirmede gerçek bir değere çevrilebilirdi.
- **Belirsizlik bandı (E2):** Kural, eşik ve bandın başını (`uncertain_from`) taşır. `0 ≤ uncertain_from ≤ eşik ≤ 1` olmalıdır.
  - Skor eşiğe eşit ya da eşikten yüksekse tespit kesindir.
  - Skor `uncertain_from` ile eşik arasındaysa tespit belirsizdir: eylemi uygulanır ve `Replacement.uncertain` (uyarılarda `Finding.uncertain`) ile işaretlenir.
  - Skor bandın altındaysa tespit atılır.
  - **Bant engellemeyi tetiklemez:** engelle eylemli bir etiketin belirsiz tespiti maskelenir. Böylece bir yanlış alarm bütün mesajı durdurmaz, olası veri de açıkta kalmaz.
- **Varsayılan politika `kvkk-varsayılan` ön ayarıdır:**
  - Her etiket maskelenir. Eşik 0,5, bant 0,3'ten başlar.
  - Bugün bantta tek bir tespit var: bağlamsız, bütün oktetleri tek haneli IPv4 (`1.2.3.4`, skor 0,3). [0027](0027-kaliba-dayali-taniyicilar.md)'de eşiğin altında kalıyordu, şimdi belirsiz olarak maskelenir.
  - `kvkk-katı` ve `log-temizleme` adları planlanmıştır. Kullanılırsa "henüz yok" hatası verir.
- **API:** Python'da `session(min_score=)` kaldırıldı, yerini `policy` aldı. `analyze(min_score=)` olduğu gibi kalır.

## Reddedilenler

- **Daha küçük bir eylem kümesi** (yalnızca maskele ve izin; ya da uyar olmadan üçü): Engelle ve uyar gateway'le gelince şema genişlerdi. Uyar, eşik ayarlanırken neyin geçtiğini görmeyi sağlar.
- **Eylemi etiket grubuna bağlamak** (kimlik, iletişim, ağ, m.6): Daha az ayar olurdu ama denetim kabalaşırdı. Gruplar gerekirse ön ayarla verilir.
- **Eylemi etiket ve kaynağa bağlamak** (aynı etiket tanıyıcıdan ve NER'den gelince farklı eylem): Şema büyürdü. Kaynağa göre fark eşikle kurulabilir.
- **Engellemeyi sonuçta işaret olarak döndürmek** (`Masked.blocked`): Çağıran işareti görmezden gelirse metin giderdi. Fail-closed ilkesine aykırıdır.
- **Bantta varsayılan eylemi uyar yapmak:** Bantta kalan gerçek veri açıkta kalırdı. Yanlış alarmın bedeli yanıt kalitesidir, sızıntı değil.
- **Bantsız tek eşik:** Eşiğin biraz altında kalan veri sessizce sızardı. Bant, eşiği düşürmeden bu veriyi yakalar ve hangi tespitlerin belirsiz olduğunu gösterir.

## Sonuç

- `Session::mask` artık `Result` döndürür. Bu Rust'ta kırıcı bir değişikliktir ve CHANGELOG'da yazılıdır.
- Bant varsayılan olarak açıktır, ama bugün yalnızca tek haneli IPv4'ü etkiler. Açık bölümde bantta tespit yok. Geri yerleştirme seti 535/539'da kaldı.
- Model katmanı gelince bant asıl işini görecek: NER skorları yapısal tanıyıcılarınki gibi 0,99'da toplanmaz.
- Sonraki işe kalanlar:
  - politika dosyası (YAML), çekirdeğin dışında okunur;
  - izin ve engel değer listeleri;
  - `mahrem policy check`;
  - `kvkk-katı` ve `log-temizleme` ön ayarları. KVKK m.6 kategorilerinin bu ön ayarlardaki varsayılan eylemi henüz kararlaştırılmadı.

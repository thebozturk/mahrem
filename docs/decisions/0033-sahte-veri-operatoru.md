# 0033: Sahte veri operatörü: yalnızca ad ve e-posta, parça parça eşleme

Durum: kabul edildi
Tarih: 2026-12-08

## Bağlam

ROADMAP'in v0.5 maddesindeki dördüncü operatör Türkçe sahte veri. PRD'de FR-05 ve FR-08'de geçiyor: değer yerine gerçekçi bir sahte değer yazılır, LLM'in yanıtı yer tutucudan daha doğal olur. Ek uyumu bu operatörde de geçerlidir. [0032](0032-operatorler.md) `sahte` adını ayırmış, işi sonraya bırakmıştı. Sahte değer üreticileri çekirdekte zaten vardı ([0010](0010-sahte-deger-ureticileri.md)).

Etiketten farkı, LLM'in sahte değeri bir yer tutucu olarak değil sıradan bir ad olarak görmesidir. Yanıtta adı tam yazmayabilir ("Elif Hanım"), başka bir sözcüğe benzetebilir ya da kendisi aynı adı yazabilir. Üç kararı proje sahibi onayladı: adın parça parça eşlenmesi, çakışma ve kaçış kuralları, ilk sürümün yalnızca ad ve e-postayı kapsaması.

## Karar

- **Yalnızca kişi adı (`PERSON`) ve e-posta (`EMAIL`).** Öteki etiketlerde `sahte` politika kurulurken hata verir. Hata, numaralarda `kısmi`, `hash` ya da `etiket` önerir.
  - **Numaralar (TCKN, YKN, VKN, IBAN, kart, telefon) dışarıda.** Checksum'ı tutan rastgele bir numaranın gerçek birine ait olma olasılığı küçük değil. Sahte veri gerçek bir konuşmanın içinde LLM sağlayıcısına gider; bu kişinin numarası konuşmanın içeriğiyle yan yana dururdu. [0010](0010-sahte-deger-ureticileri.md)'daki "denk gelmesi tesadüftür" gerekçesi sentetik metin içindi, gerçek konuşma için geçerli değil.
  - **Adres, tarih, yaş ve m.6 dışarıda.** Sahte değer yanıtın anlamını değiştirir. Adrese göre tavsiye yere bağlıdır, LLM yaştan ve tarihten hesap yapar, sahte bir hastalık yanıtı tümden değiştirir.
  - **Kurum, gizli bilgi, IP ve MAC sonraya kaldı.** Kurumda türün (okul, banka, şirket) korunması gerekiyor.
- **E-posta `example.com` alan adındadır** ([0016](0016-sahte-eposta-example-com.md)). Alan adı ayrılmış olduğu için gerçek bir adrese denk gelmez.
- **Ad parça parça eşlenir.** Son parça soyadından, öncekiler addan bir sahte parça alır. Tek parçalı bir ad, yalnızca soyadı listelerinde geçiyorsa soyadı sayılır.
  - Aynı gerçek parça oturum boyunca aynı sahte parçayı alır. Ayşe Demir ile Ayşe Yılmaz'ın sahte adları aynıdır, soyadları farklıdır.
  - Böylece yanıtta tek başına geçen bir parça da tek anlama gelir ve geri çevrilir: `Elif Hanım` → `Ayşe Hanım`, `Yalçın ailesi` → `Demir ailesi`.
  - Harf dışı karakter içeren (`M. Ali`) ya da beş parçadan uzun ad yer tutucu alır. Tire kullanılabilir (`Ayşe-Nur`).
- **Cinsiyet korunur.** Ad listelerdeyse cinsiyeti oradan gelir. Değilse adın yanındaki hitaptan çıkarılır (ardından `Hanım`, `Bey`; önünde `Bayan`, `Bay`). O da yoksa iki cinsiyette de kullanılan bir ad seçilir. Cinsiyet metindeki "Hanım" ya da "Bey"den zaten belli oluyor, sahte ad bunu ek bir bilgi olarak açmaz.
- **Sahte adlar ayrı listelerden seçilir.** Bu listeler:
  - Türkçede sıradan sözcük olan adları almaz (Umut, Duygu, Kaya, Demir, Uzun). Yanıtta cümle başında büyük harfle yazılan bir sözcük ad sanılırdı.
  - Yer adı olan adları almaz (Fatih, Levent, Aydın).
  - Bir adı hem ad hem soyadı listesine koymaz.
  - Yalnızca harften oluşan, en az üç harfli adlar içerir.
  - İki cinsiyette de kullanılan, sözcük olmayan ad az. Liste dört addır (İlkay, Nurhan, Ekin, Tuna); tükenirse cinsiyeti rastgele bir ad seçilir.
- **Çakışma:** sahte değer, oturumun girdilerinde geçen hiçbir sözcükle ve başka bir sahte değerle aynı olamaz. Girdiler gerçek değerleri de içerdiği için bir gerçek ad hiçbir zaman sahte ad olarak seçilmez. Uygun değer kalmadıysa değer yer tutucu alır ve sonraki mesajlarda da yer tutucuda kalır.
- **Kaçış:** girdide daha önce verilmiş bir sahte değer geçerse (kullanıcı gerçekten Elif adlı birinden söz ederse), o metin kendi sahte değerini alır ve yanıtta yazıldığı gibi geri gelir. Bu, [0021](0021-bozuk-etiket-ve-kacis.md)'deki yer tutucu kaçışının karşılığıdır. Girdideki bir sahte e-posta adresi zaten e-posta olarak bulunur ve kendi sahte değerini alır.
- **Geri yerleştirme:**
  - E-postalar her yazımda bulunur. Ad parçaları sözcük sınırında ve büyük harfle başlıyorsa bulunur. Küçük harfli `elif` ve ekin bitişik yazıldığı `Elifin` bulunmaz.
  - Bulunan değer gerçeğiyle değiştirilir, ardındaki ek gerçeğe göre yeniden çekimlenir. Ad yanıtta büyük harfle yazılmışsa gerçeği de büyük harfle yazılır.
  - Yanıtta bulunanlar `Unmasked.fakes`'te döner; yer tutucularla (`tags`) karışmaz, çünkü numaraları yoktur.
- **Maskelemede ek sahte değere göre çekimlenir:** `Ayşe Demir'in` → `Elif Yalçın'ın`. Değer büyük harfle yazılmışsa sahte değer de büyük harfle yazılır.
- **Tohum:** her oturum rastgele bir tohum alır (std'nin `RandomState`'i, yeni bağımlılık yok). Sahte değer gerçek değerden bağımsız seçildiği için tohum gizli değildir. Testler ve ölçüm için `SessionOptions::with_seed`, Python'da `seed=` vardır. Aynı tohum, aynı sürümde aynı mesajlara aynı sahte değerleri verir.

## Reddedilenler

- **Oturumlar arasında tutarlı sahte değer** (gerçek değerden türetilen): anahtarsız türetme sözlükle geri çevrilir, anahtarlı türetme `hash`'in işini yapar. Sahte değerin amacı yanıtın kalitesidir, logları birleştirmek değil.
- **Yalnızca tam adın geri yerleşmesi:** Daha basit, ama LLM'in sık yazdığı "Elif Hanım" yanıtta sahte haliyle kalır ve kullanıcı yanlış adı görür.
- **Numaralar için ayrılmış ya da test aralıkları** (kart ağlarının test BIN'leri gibi): Her etiket için kaynaklı bir araştırma gerekir; TCKN'de böyle bir aralık bilinmiyor. Gerekirse etiket etiket eklenebilir.
- **Sahte değeri `TagForm::Fake` olarak `tags`'e koymak:** Sahte değerin numarası yok, ad parçası birden çok kişiye ait olabilir. Ayrı bir liste daha açık.

## Sonuç

- `conformance/fakes.jsonl`'da 14 vaka var; Rust ve Python aynı sahte değerleri üretir. Beklenen çıktıları çekirdek üretti ve hepsi elle okundu.
- [Ölçüm](../../reports/restore-v0-fake/README.md): geri yerleştirme setinde sahte değer alan ve yalnızca kanonik yer tutucu içeren 289 vakanın 285'i (%98,6) geçiyor. Geçmeyen 4 vaka, etiketle de geçmeyen yabancı adlar. 20 farklı tohumda sonuç aynı. Yanıtlar yeniden yazılarak ölçüldü; gerçek bir LLM'in sahte adlarla ne yazdığı ölçülmedi.
- Ölçüm sırasında bir hata bulundu ve düzeltildi: `ʼ` (U+02BC) Unicode'da harf sayıldığı için `Aliʼnin`'de ad sözcük sınırında bulunmuyordu. Bilinen değer araması da bundan etkileniyordu.
- Sınırlar:
  - LLM yanıtta aynı adı kendiliğinden yazarsa (örnek olarak "Elif"), o ad da gerçeğiyle değiştirilir.
  - Yanıtın kendisi sonraki sahte değer seçiminde dikkate alınmaz; yalnızca girdiler alınır.
  - Listede olmayan adlarda cinsiyet hitap yoksa bilinmez.
- ROADMAP'in operatörler maddesi tamamlandı.

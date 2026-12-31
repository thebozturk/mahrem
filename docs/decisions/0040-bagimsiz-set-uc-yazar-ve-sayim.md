# 0040: İkinci bağımsız geri yerleştirme seti: üç yazar, çoğunluk ve aracın saydığı çözülmeyenler

Durum: kabul edildi
Tarih: 2026-12-30

## Bağlam

Kapı 2'nin geri yerleştirme ölçütü (≥ %99) ilk bağımsız sette sağlanmadı: tek ölçüm 287/300 (%95,7) ([rapor](../../reports/restore-blind-v0/README.md)). O set artık geliştirme setidir; ölçüt ancak yeni bir sette yeniden ölçülebilir ([0035](0035-bagimsiz-geri-yerlestirme-seti.md)).

İlk set [0035](0035-bagimsiz-geri-yerlestirme-seti.md)'in yazdığı gibi kurulamadı:

- **Karar yükü taşınamadı.** Formda 70 vaka vardı ve proje sahibi birini okudu. Gerisine sonradan yazılan kurallar, üçüncü bir model ve üç vakada motorun yazarı karar verdi.
- **Yazarlar çözülmeyen sayısını yanlış yazdı.** Geçmeyen 13 vakanın 10'unda metin doğruydu, yalnızca sayı farklıydı: yazarlar `<İmza>` gibi numarasız parçaları yer tutucu saymıştı.
- **Yanıtları tek bir model yazdı**, o model beklenen çıktının da iki yazarından biriydi.

## Karar

İkinci set `restore-blind-v1`'dir. [0035](0035-bagimsiz-geri-yerlestirme-seti.md)'in şu maddeleri değişir; gerisi (300 vaka, motor yalnızca maskeler, mühür, tek ölçüm, yerel uç) aynen geçerlidir.

- **Üç yazar.** Beklenen metni Claude dışındaki üç model ailesi, birbirinden habersiz yazar. 0035 iki aile diyordu.
- **Çoğunluk.** Üç metinden en az ikisi birebir aynıysa beklenen metin odur. 0035 uyuşmazlıkta kararı proje sahibine veriyordu.
- **Proje sahibine kalan.** Yalnızca aynı metni yazan iki yazarın çıkmadığı vakalar. Form her vakada metinlerin ayrıştığı yeri gösterir.
  - Proje sahibinin karar vermediği vaka sete girmez ve ölçümde geçmemiş sayılır: oran, setteki vakalarla kararsız vakaların toplamına bölünür.
  - Motorun yazarı bu vakalara karar vermez.
- **Çözülmeyen sayısı.** Yazarlar saymaz; araç yanıttan hesaplar. Tanım [maskeleme kılavuzundan](../masking.md#placeholders-the-llm-changes) ve [0021](0021-bozuk-etiket-ve-kacis.md)'dendir: etiket adı ve numarası olan, tabloda karşılığı bulunmayan yer tutucu. Numarasız ayraçlı parça yer tutucu değildir. Kılavuza bu satır ve 0021'in biçim kuralları (ayraçlar, ayraçsız biçim, İngilizce eş adlar) eklendi.
- **Örneklem okuması yok.** 0035 uyuşan vakaların %10'unu proje sahibine okutuyordu. Bu yapılmayacağı için karara yazılmaz; denetimin yerini üçüncü yazar alır.
- **Yanıtlar üç modele bölünür.** Her model belgelerin üçte birine yanıt yazar. Üçü de aynı zamanda yazardır.
- **Belgeler.** Havuz aynıdır: altın set v0'ın açık bölümünde span'i olan 560 belge. Önce ilk sette kullanılmamış belgeler alınır; kullanılmış belgeye ilk settekinden başka bir iş verilir.
- **Rapor iki oran verir:** metin ve sayı birlikte (Kapı 2'nin sayısı) ve yalnızca metin.

## Reddedilenler

- **Ayrışan vakayı setten çıkarıp oranı kalanlar üzerinden vermek:** Üç modelin anlaşamadığı vakalar zor vakalardır; çıkarmak oranı yükseltir.
- **Ayrışan vakada dördüncü bir modele sormak:** Karar yine bir modelin olur ve yeni bir ailenin aynı koşullarda çalıştırılması gerekir. İlk sette böyle 3 vaka vardı; okunabilir bir sayı.
- **Sayıyı motorun tanıyıcısıyla hesaplamak:** En kolayı bu, ama motor kendi sayısını doğrulamış olur. Sayaç ayrı yazıldı ve yalnızca etiket adlarını çekirdekten alır.
- **Sayıyı ölçütten çıkarmak:** Kapının tanımını ölçümden sonra değiştirmek olurdu. Yalnızca metne bakan oran raporda ayrıca verilir.
- **Yalnızca kullanılmamış belgeler:** İlk sete girmeyen 260 belge 300 vakaya yetmiyor.

## Sonuç

- Araç değişti (`mahrem-datagen restore`): `expected` yalnızca metin ister, `merge` üç yazar alır ve sayıyı hesaplar, `build` kararsız vakayı `--allow-undecided` ile setin dışında bırakır. Yanıt planına `prior`, `part` ve `parts` eklendi. Kılavuz: [docs/datagen.md](../datagen.md#bağımsız-geri-yerleştirme-seti).
- Yazar istemine iki kural eklendi, ikisi de kılavuzda yazılı: numarasız ayraçlı parça yer tutucu değildir; değerden sonra ayrı yazılan `de`/`da` ve soru eki uyuma girer ([0039](0039-baglac-ve-soru-eki-uyumu.md)).
- Sayaç ilk setin 300 yanıtında denendi: hiçbirinde çözülmeyen yer tutucu bulmuyor. Yazarlar 10 vakada toplam 16 saymıştı.
- **Sınırlar:**
  - Üç model aynı yanlışı yazarsa kimse yakalamaz ve motorun doğru çıktısı hata sayılır. İnsan yalnızca ayrışan vakaları okur.
  - Sayacı motorun yazarı yazdı; kılavuzu aynı biçimde yanlış okumuş olabilir. Ayraç içindeki bilinmeyen adlar sayılmaz; bu vakalar üretim raporunda listelenir ve mühürden önce bakılır.
  - Belgelerin bir bölümü ilk setle ortaktır; yanıtların hepsi yenidir.
  - Yanıtı yazan model, o vakanın üç yazarından biridir.
  - 300 vakada %99, en çok 3 hata demektir; kararsız bırakılan her vaka bunlardan biridir.

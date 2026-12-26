# Etiketleme iş akışı

Altın set v1'de her etiket bu iş akışından geçer ([0034](decisions/0034-altin-set-etiketlerinin-onayi.md)). Kaynakların uyuşmadığı belgeyi ve uyuşanlardan bir örneklemi insan okur.

Bugün yalnızca ilk adım vardır: kaynakların birleştirilmesi. Yerel LLM'in önerisi, Argilla'ya aktarım, örneklem ve ikinci etiketleyici uyumu sonraki adımlardır.

## Kaynakların birleştirilmesi

```sh
mahrem-datagen label merge --gold data/gold-v1/gold-v1.open.jsonl \
  --gold data/gold-v1/gold-v1.closed.jsonl \
  --source ner=runs/gold-v1/mahrem.predictions.jsonl \
  --lexicon degerler.toml --out data/label/gold-v1
```

- **Aday:** `--gold` ile verilen altın kayıtlar. Span'leri üreticinin yer tutucularından gelir. Her dosya bir bölümdür.
- **Kaynaklar:**

| Kaynak | Ad | Nereden gelir |
| --- | --- | --- |
| Tanıyıcılar | `taniyici` | Çekirdeğin tanıyıcıları, belirsizlik bandıyla (0,3'ten) |
| Tekrarlar | `tekrar` | Belgede etiketlenmiş bir değerin etiketsiz kalan öbür geçişleri ([0026](decisions/0026-oturum-bildigi-degerleri-arar.md)) |
| Sözlükler | `sozluk` | Setin etiketli değerleri, `--lexicon` dosyaları ve çekirdeğin ad listeleri |
| NER ve öteki modeller | `--source`'taki ad | [Tahmin dosyası](gold-set/README.md); `mahrem-bench predict --ner` ya da `tools/candidates/predict.py` yazar |

- **Tahmin dosyası** adaydaki her belgeyi içermelidir. Eksik belge "bulgu yok" sayılmaz, komut durur.
- **Doğrulama:** Aday ve tahmin dosyaları altın setin doğrulayıcısından geçer; hata varsa komut durur. İki aday dosyasının adı aynı olamaz.
- **`mahrem-bench predict` çıktısı** tanıyıcıların adaylarını da içerir. Tanıyıcının aynı skorla verdiği span o dosyanın kaynağına sayılmaz; `--ner` ile yazılan model span'leri skorsuzdur ve sayılır. `tools/candidates/predict.py merge` skorları sildiği için birleştirilmiş dosya kaynak olarak verilmez.
- **Sözlük dosyası** veri üretiminin [değer listesi](datagen.md#eğitim-verisi-girdileri) biçimindedir.

### Uyuşmazlık türleri

| Tür | Ne demek |
| --- | --- |
| `eksik` | Bir kaynak, adayda hiçbir span'e değmeyen bir değer buldu |
| `bant` | Aynısı, ama tanıyıcının skoru eşiğin (0,5) altında |
| `sinir` | Kaynak ile aday aynı etikette, sınırları farklı; tekrar ve sözlükte: aday, bilinen değerin yalnızca bir parçasını etiketlemiş |
| `etiket` | Kaynak ile aday aynı yerde farklı etiket veriyor |
| `yapisik` | Adaydaki numara ya da e-posta span'in dışında sürüyor: bitişik rakam, `-`, `.` ya da `/` ve etiketsiz rakam (`1234567-5001`), e-postada harf (`…@example.com.com`) |

- **Uyuşmazlık sayılmayan:** Adaydaki bir span'i bir kaynağın bulamaması. Değeri üretici yerleştirdi; orada olduğu kesindir.
- **Zayıf kaynaklar:** Tekrar ve sözlük adayda olmayan değeri `eksik` diye yazar. Bir aday span'ine değen bulguları atılır ("Atatürk Caddesi"ndeki ad gibi). Tek istisna: bulgu aynı etiketli aday span'ini içine alıyor ve ondan uzunsa `sinir` olur (`Ayşe Kaya`'da yalnızca `Kaya` etiketli).
- **Düşük skor:** Belirsizlik bandı yalnızca tanıyıcılarındır. Skoru eşiğin altında kalıp bir aday span'ine değen tanıyıcı bulgusu atılır. Tahmin dosyasındaki span modelin kendi eşiğini geçmiştir; skoruna bakılmaz.
- **Tekrarın sınırları:** Span'in içinde kalmış kesme işaretli ek (`Zerrin'in`) aramada sayılmaz. Yaş, 3 karakterden kısa metin ve 5 harf ve rakamdan kısa numara aranmaz. Tanıyıcı aynı aralığı başka etiketle bulursa bulgu tanıyıcının adıyla çıkar.
- **Elle yazılmış belge:** Adayı yoktur; uyuşmazlığı olmasa da okunur (`elle-yazilmis`).

### Sözlüğün kuralları

- Ad, adres, kurum ve özel nitelikli veri aranır. Numaraları tanıyıcılar bulur.
- Arama Türkçe küçük harfle ve sözcük sınırında yapılır. Değerin sözcükleri arasında en çok 3 noktalama ya da boşluk olabilir (`No: 75 Kat: 8`).
- Tek sözcüklü ad, adres ve kurum metinde büyük harfle başlamalıdır ve cümlenin ya da satırın başında bulunmaz ("Uzun bir süre…"). Unvan kısaltmasının noktası cümle bitirmez (`Dr. Ayşe`). Çok sözcüklü değerde bu iki koşul aranmaz.
- Tamamı büyük harfle yazılmış sözcük de ad listesinde aranır (`AYŞE`). Çekirdeğin "hem ad hem sözcük" listesindekiler (`DENİZ`) orada aranmaz; liste kısadır, `UZUN` ve `KARA` gibi soyadları yine bulunur. Tamamı büyük harfli belgede bu, boşuna okunan belge demektir.
- Özel nitelikli, tek sözcüklü ve en az 5 harfli değer en çok 6 harflik ekle de bulunur (`astımı`). Kısa değerde ek aranmaz: `Laz`, `lazım`'ı bulurdu.
- **Bulunmayanlar:** küçük harfle yazılmış tek sözcüklü ad (`ayşe`), cümle başındaki tek sözcüklü ad ve 3 harften kısa değer.

### Çıktılar

- `birlestirme.jsonl`: belge başına durum (`uyusan`, `uyusmazlik`, `elle-yazilmis`) ve uyuşmazlıklar: tür, aralık, etiket, metin, kaynaklar, skor ve değdiği aday span. Belgenin değerlerini içerir; `data/` altında durur.
- `birlestirme.json`: girdilerin özetleri ve sayılar (toplam, bölüm ve metin türü başına; türe ve kaynağa göre). Değer içermez.

## Altın set v0'ın açık bölümünde

Komut, v0'ın açık bölümünde yalnızca gömülü kaynaklarla (NER'siz) çalıştırıldı. Bu bir ölçüm raporu değil, kuralların ayarlandığı pilottur.

- 681 belgenin 31'i (%4,6) uyuşmazlık: `eksik` 27, `etiket` 16, `sinir` 2, `yapisik` 2.
- **Bilinen eksikler yakalandı:** Modelin yer tutucusuz yazdığı IP, MAC ve seri numaraları 16 belgede 26 değer olarak çıktı. `gold-v0-001299`'daki `…@example.com.com` hem `yapisik` hem `sinir` olarak çıktı. Bir test bunu denetler.
- **Sözlük kendi değerlerini buluyor:** Açık bölümde etiketlenmiş her ad, adres, kurum ve özel nitelikli değer, başka bir belgeye aynen yazılınca bulunuyor (yukarıdaki "bulunmayanlar" dışında). Bir test bunu da denetler.
- **`etiket` uyuşmazlıklarının 16'sı da tanıyıcının bilinen yanlışı:** 5 ile başlayan hesap numarası telefon, checksum'ı tutan numara VKN ya da kart sanılıyor. Adayın etiketi doğru.
- **Sözlük ve tekrar v0'da bir şey bulmadı:** Üretim, yer tutucu dışındaki adı zaten reddediyor ve v0 her geçişi etiketliyor. Sözlüğün ilk hali 26 belgeyi boşuna okutuyordu (`lazım`, cümle başındaki `Uzun`, `Sen`); yukarıdaki iki kural bunun üzerine eklendi. Kalan tek bulgu bir `dernek` sözcüğü.

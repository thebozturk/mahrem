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
- **Sözlük dosyası** veri üretiminin [değer listesi](datagen.md#eğitim-verisi-girdileri) biçimindedir.

### Uyuşmazlık türleri

| Tür | Ne demek |
| --- | --- |
| `eksik` | Bir kaynak, adayda hiçbir span'e değmeyen bir değer buldu |
| `bant` | Aynısı, ama kaynağın skoru eşiğin (0,5) altında |
| `sinir` | Kaynak ile aday aynı etikette, sınırları farklı |
| `etiket` | Kaynak ile aday aynı yerde farklı etiket veriyor |
| `yapisik` | Adaydaki numara ya da e-posta span'in dışında sürüyor (`…@example.com.com`) |

- **Uyuşmazlık sayılmayan:** Adaydaki bir span'i bir kaynağın bulamaması. Değeri üretici yerleştirdi; orada olduğu kesindir.
- **Zayıf kaynaklar:** Tekrar ve sözlük yalnızca `eksik` yazar. Bir aday span'ine değen bulguları atılır ("Atatürk Caddesi"ndeki ad gibi).
- **Düşük skor:** Skoru eşiğin altında kalıp bir aday span'ine değen bulgu atılır.
- **Elle yazılmış belge:** Adayı yoktur; uyuşmazlığı olmasa da okunur (`elle-yazilmis`).

### Sözlüğün kuralları

- Ad, adres, kurum ve özel nitelikli veri aranır. Numaraları tanıyıcılar bulur.
- Arama Türkçe küçük harfle ve sözcük sınırında yapılır.
- Ad, adres ve kurum metinde büyük harfle başlamalıdır. Tek sözcüklü olanı cümlenin ya da satırın başında bulunmaz ("Uzun bir süre…").
- Özel nitelikli, tek sözcüklü ve en az 5 harfli değer en çok 6 harflik ekle de bulunur (`astımı`). Kısa değerde ek aranmaz: `Laz`, `lazım`'ı bulurdu.

### Çıktılar

- `birlestirme.jsonl`: belge başına durum (`uyusan`, `uyusmazlik`, `elle-yazilmis`) ve uyuşmazlıklar: tür, aralık, etiket, metin, kaynaklar, skor ve değdiği aday span. Belgenin değerlerini içerir; `data/` altında durur.
- `birlestirme.json`: girdilerin özetleri ve sayılar (toplam, bölüm ve metin türü başına; türe ve kaynağa göre). Değer içermez.

## Altın set v0'ın açık bölümünde

Komut, v0'ın açık bölümünde yalnızca gömülü kaynaklarla (NER'siz) çalıştırıldı. Bu bir ölçüm raporu değil, kuralların ayarlandığı pilottur.

- 681 belgenin 31'i (%4,6) uyuşmazlık: `eksik` 27, `etiket` 16, `sinir` 2, `yapisik` 2.
- **Bilinen eksikler yakalandı:** Modelin yer tutucusuz yazdığı IP, MAC ve seri numaraları 16 belgede 26 değer olarak çıktı. `gold-v0-001299`'daki `…@example.com.com` hem `yapisik` hem `sinir` olarak çıktı. Bir test bunu denetler.
- **`etiket` uyuşmazlıklarının 16'sı da tanıyıcının bilinen yanlışı:** 5 ile başlayan hesap numarası telefon, checksum'ı tutan numara VKN ya da kart sanılıyor. Adayın etiketi doğru.
- **Sözlük ve tekrar v0'da bir şey bulmadı:** Üretim, yer tutucu dışındaki adı zaten reddediyor ve v0 her geçişi etiketliyor. Sözlüğün ilk hali 26 belgeyi boşuna okutuyordu (`lazım`, cümle başındaki `Uzun`, `Sen`); yukarıdaki iki kural bunun üzerine eklendi. Kalan tek bulgu bir `dernek` sözcüğü.

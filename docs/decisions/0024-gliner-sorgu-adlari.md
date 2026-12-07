# 0024: GLiNER sorgu adları

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

GLiNER, aranacak varlıkları adlarıyla alır. Ad, istemin parçasıdır. Başlangıç modeli `newmindai/gliner2.5-kvkk-tr-v2` 115 Türkçe adla eğitildi; adlar modelle gelen `kvkk_schema.json`'da. Model kartına göre en iyi sonucu açıklamasız, çıplak adlar veriyor.

Aday ölçümünde Mahrem'in etiketleri bu adlardan 34'üne eşlendi ([`predict.py`](../../tools/candidates/predict.py)). Ama bu eşleme ince ayara uygun değil:
- Bazı etiketler birden çok ada bölünmüş: inanç, üyelik, gizli bilgi, kayıt numarası.
- Bazı etiketlerin karşılığı yok (YKN, MAC adresi) ya da karşılığı dar ("doğum tarihi").
- `şirket adı` modelin şemasında kapsam dışı işaretli.

## Karar

- **Her Mahrem etiketine tek bir Türkçe sorgu adı verilir, açıklama eklenmez.** Adlar [`docs/training/query-names.toml`](../training/query-names.toml)'dadır. Eğitim betiği ve ileride `mahrem-ner` aynı dosyayı okur.
- **32 etiketin 25'inde başlangıç modelinin bildiği ad kalır.** Model bu adlarla öğrendiğini ince ayara taşır.
- **Yedi ad değişir ya da yenidir:**

| Etiket | Ad | Neden |
| --- | --- | --- |
| `ORGANIZATION` | kurum adı | `şirket adı` modelde kapsam dışı ve yalnızca şirketleri kapsıyor; Mahrem'de okul ve hastane de var. |
| `HEALTH` | sağlık bilgisi | `hastalık` ilacı, tedaviyi ve engelliliği kapsamıyor. |
| `DATE` | kişiye ait tarih | Model yalnızca `doğum tarihi`ni biliyor. Mahrem'in etiketi bir kişiye bağlı her tarihtir. |
| `MEMBERSHIP` | dernek, vakıf veya sendika üyeliği | Modeldeki iki ad tek etikette birleşiyor. |
| `SECRET` | parola veya erişim anahtarı | `parola` ile `oturum anahtarı` birleşiyor. |
| `YKN` | yabancı kimlik numarası | Modelin şemasında yok. |
| `MAC_ADDRESS` | MAC adresi | Modelin şemasında yok. |

## Reddedilenler

- **Etiket başına birden çok ad:** İstem uzar, adlar aynı span için yarışır ve çıktıların birleştirilmesi gerekir.
- **Açıklamalı sorgu:** Model kartına göre başlangıç modelinde birkaç puan düşük sonuç veriyor.
- **İngilizce adlar:** Başlangıç modeli Türkçe adlarla eğitildi.

## Sonuç

- **Ad, modelin parçasıdır.** Bir ad değişirse model yeniden eğitilir ve yeniden ölçülür.
- **`BELIEF` için ad `dini inanç`.** Etiket felsefi inancı da kapsıyor. Bunu eğitim verisindeki değerler öğretir.

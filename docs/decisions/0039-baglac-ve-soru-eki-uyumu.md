# 0039: Değerden sonra ayrı yazılan bağlaç ve soru eki de uyuma girer

Durum: kabul edildi
Tarih: 2026-12-30

## Bağlam

[0020](0020-ek-cekimi.md) geri yerleştirmede yalnızca yer tutucuya bitişik eki yeniden kurar. LLM bağlacı da yer tutucuya göre seçer: `<KİŞİ_1>'in de`. Gerçek değer kalın ünlüyle bitiyorsa sonuç yanlış kalır: *Akın'ın de*.

[Bağımsız setteki ölçümde](../../reports/restore-blind-v0/README.md) metni yanlış çıkan 3 vakanın 2'si buydu. Setin yanıtlarında yer tutucudan sonra `de`/`da` 8 yerde geçiyor. Geliştirme setinde (`restore-v0`) böyle bir vaka yoktu.

## Karar

- **Kapsam:** Geri yerleştirilen değerden ya da ekinden sonra tek boşlukla ayrı yazılan iki harfli sözcük: bağlaç `de`/`da` ve soru eki `mı`/`mi`/`mu`/`mü`.
- **Yalnızca ünlü değişir.** Ayrı yazılan bağlaç `te`/`ta` olmaz; `te` yazılmışsa dokunulmaz.
- **Uyulan ses:** Değere ek yazıldıysa ekin son ünlüsü, yazılmadıysa değerin okunuşu (0020'deki okunuş kuralları). Sözcük okunuşlardan birine zaten uyuyorsa değişmez.
- **Büyük harf korunur:** `DE` → `DA`.
- **Dokunulmayanlar:** çözülmeyen yer tutucu, kaçışa giren yer tutucu, sözcükten sonra harf, rakam, tire, eğik çizgi, `@` ya da kesme işareti gelen yerler ve noktadan hemen sonra harf gelen yerler (`de-facto`, `de/da`, `de.vries@example.com`). Başka hiçbir iki harfli sözcük tüketilmez: orada bir yer tutucu başlayabilir (`<KİŞİ_1> IP 1`).
- **Soyadı öbeği:** `de`/`da` şu iki durumda değişmez: ardından `la`, `las`, `los` ya da `le` geliyorsa (`de la Cruz`); eksiz yazılmış bir kişi adından sonra, ardından büyük harfli sözcük geliyorsa (`Maria de Souza`). Soru eki bu korumaya girmez.
- Sahte değer operatöründe de aynı kural çalışır: bağlaç gerçek değere göre düzelir.

## Reddedilenler

- **Soru ekinin çekimli biçimleri** (`mıdır`, `mısınız`, `miydi`): Ölçümde örneği yok; iki harfli biçim dar ve güvenli.
- **Her yerde büyük harf koruması:** "Ayşe de Ankara'da" gibi doğru cümlelerde bağlacı düzeltmeyi engellerdi. Koruma yalnızca eksiz kişi adında var; orada da düzeltme yapılmaz, yanlış yazılmış bağlaç olduğu gibi kalır.
- **Yazım hatalı kurum adında iyelik ekini tahmin etmek** (*Marmara Bnakası'nda*, ölçümdeki üçüncü vaka): "-sı ile biten her kurum adı tamlamadır" gibi bir kural doğru çalışan adları bozabilir. Bilinen sınır olarak [kılavuza](../masking.md#suffixes) yazıldı.

## Sonuç

- `restore-v0`: 535/539, değişmedi. Sahte değerle 285/289, değişmedi.
- `restore-blind-v0`: 287/300'den 289/300'e. Bu, Kapı 2'nin sayısını değiştirmez: o ilk ölçümdür ([0035](0035-bagimsiz-geri-yerlestirme-seti.md)).
- `conformance/session.jsonl`'a 6 vaka eklendi.
- Eksiz kişi adından sonra, büyük harfli sözcükten önceki yanlış bağlaç düzelmez (*Maria de Ankara'da*).
- Türkçe olmayan bir yanıtta değerden sonra gelen `de` de değişir (İspanyolca, Fransızca, Portekizce).

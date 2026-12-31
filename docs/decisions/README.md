# Kararlar

Kalıcı tasarım kararlarının kısa kayıtları. Amaç, yeni bir oturumda (insan ya da ajan) aynı tartışmanın baştan yapılmasını ve bilerek reddedilmiş bir yolun yeniden önerilmesini önlemek.

## Ne zaman kayıt açılır?

- Birden fazla makul yol vardı ve biri seçildi.
- Bir yol denendi ya da tartışıldı ve reddedildi.
- Kodu okuyan birinin "neden böyle?" diye soracağı bir şey yapıldı.

Küçük uygulama ayrıntıları için kayıt açılmaz; onlar kod yorumuna yazılır.

## Kurallar

- Dosya adı: `NNNN-kisa-baslik.md`, sıra numarasıyla (`0002-...`).
- Kayıt silinmez ve yeniden yazılmaz. Karar değişirse yeni kayıt açılır, eskisinin durumu "yerini NNNN aldı" yapılır.
- Yarım sayfayı geçmez.

## Şablon

```markdown
# NNNN: Başlık

Durum: kabul edildi | yerini NNNN aldı
Tarih: YYYY-AA-GG

## Bağlam

Hangi sorun vardı?

## Karar

Ne seçildi?

## Reddedilenler

Hangi yollar neden seçilmedi?

## Sonuç

Bu karar neyi kolaylaştırır, neyi zorlaştırır?
```

## Liste

| No | Karar |
| --- | --- |
| [0001](0001-ajan-baglam-dosyalari.md) | Ajan bağlamı repodaki dosyalarda tutulur |
| [0002](0002-konum-birimi.md) | Span konumları code point cinsinden, bitiş hariç |
| [0003](0003-etiket-kimlikleri.md) | Etiket kimlikleri, KVKK m.6 gruplaması ve çocuk verisi |
| [0004](0004-veri-seti-crate.md) | Etiketler çekirdekte, kayıt tipleri `mahrem-dataset`'te |
| [0005](0005-account-id-etiketi.md) | Kuruma özgü kişi numaraları için `ACCOUNT_ID` etiketi |
| [0006](0006-acik-veri-setleri.md) | Açık veri setleri repoda `datasets/` altında; köken her kayıtta yazılı |
| [0007](0007-altin-set-kompozisyonu.md) | Altın setin iki bölümü aynı üretimden çıkar ve grup düzeyinde bölünür |
| [0008](0008-harness.md) | Harness LLM'den bağımsızdır; bitmiş örneklerin kaynağı shard'lardır |
| [0009](0009-llm-yerel-uc.md) | LLM istemcisi varsayılan olarak yalnızca yerel uca bağlanır |
| [0010](0010-sahte-deger-ureticileri.md) | Sahte değer üreticileri çekirdekte, listeler bu projede yazıldı |
| [0011](0011-yapisal-tarayici.md) | Yapısal tanıyıcılar regex yerine elle yazılmış bir tarayıcıyla |
| [0012](0012-benchmark-metrikleri.md) | Benchmark metrikleri: sızıntı etiketten bağımsız, payda kişisel veri içeren belgeler |
| [0013](0013-yayin-akisi.md) | Yayın akışı: etiketle tetiklenir, onaylı ortamda, anahtarsız |
| [0014](0014-tohumlarin-gizliligi.md) | Plan ve bölme tohumları kapalı bölüm açılana kadar gizli; yalnızca özetleri yayımlanır |
| [0015](0015-v0-elle-yazilmis-belge-yok.md) | Altın set v0'da elle yazılmış belge yoktur; v1'de en az %10 |
| [0016](0016-sahte-eposta-example-com.md) | Sahte e-posta adresleri yalnızca `example.com` alan adındadır |
| [0017](0017-vkn-ve-yaziyla-numaralar.md) | Bağlamsız VKN varsayılan eşikte bulunur; yazıyla yazılmış numaralar v0.1'de |
| [0018](0018-model-karari-gliner2.5-ince-ayar.md) | Model kararı: GLiNER2.5 KVKK TR'den ince ayar |
| [0019](0019-etiket-bicimi-ve-numaralandirma.md) | Yer tutucu biçimi `<AD_n>`; numara etiket başına, aynı değer aynı numara |
| [0020](0020-ek-cekimi.md) | Ek yer tutucunun dışında kalır, geri yerleştirmede okunuşa göre yeniden çekimlenir |
| [0021](0021-bozuk-etiket-ve-kacis.md) | Bozulan ve çevrilen yer tutucular çözülür, uydurulanlar kalır; girdideki yer tutucular kaçışa girer |
| [0022](0022-gliner2.5-onnx-ve-egitim-ortami.md) | GLiNER2.5 ONNX Runtime ile çalışır; eğitim bu makinede CPU'da |
| [0023](0023-egitim-verisinin-bilesimi.md) | Eğitim verisi: ikinci model ailesi, kendi senaryoları, altın setle örtüşmeyen değerler |
| [0024](0024-gliner-sorgu-adlari.md) | Her etikete tek Türkçe sorgu adı; 25'i başlangıç modelinin adı |
| [0025](0025-ince-ayar-secim-protokolu.md) | İnce ayarda seçim açık bölümde; kapalı bölüm sonda bir kez |
| [0026](0026-oturum-bildigi-degerleri-arar.md) | Oturum bildiği değerleri her mesajda arar; kayıt numaraları harf ve rakamlarıyla karşılaştırılır |
| [0027](0027-kaliba-dayali-taniyicilar.md) | Kalıba dayalı tanıyıcılar da elle yazılmış tarayıcıyla; seri numarası yalnızca bağlamla |
| [0028](0028-politika-eylemleri-ve-belirsizlik-bandi.md) | Politika: dört eylem, etiket başına, en katı kazanır; engelleme hata; belirsizlik bandında maskele ve işaretle |
| [0029](0029-on-ayarlar-ve-deger-listeleri.md) | Ön ayarlar: `kvkk-katı` m.6'yı engeller, `log-temizleme` her şeyi maskeler; izin listesi engeli de geçer, engel listesi etiketinin eylemini alır |
| [0030](0030-politika-dosyasi.md) | Politika dosyası YAML'dır, `mahrem-policy` crate'inde okunur; `yaml-rust2`'nin olay akışı, serde değil; hatalar konum verir, değer içermez; `mahrem policy check` |
| [0031](0031-gizli-bilgiler.md) | Gizli bilgiler: önekli anahtar, JWT ve özel anahtar biçimle; parola ve kodlar yalnızca önündeki bağlam sözcüğüyle; rastgelelik yalnızca bağlamla |
| [0032](0032-operatorler.md) | Operatörler: `kısmi` etikete göre sabit, `hash` HMAC-SHA256'nın 12 hanesi; anahtar zorunlu ve dosyada değil; `log-temizleme` hash'e geçti; çekirdeğin ilk bağımlılıkları `hmac` ve `sha2` |
| [0033](0033-sahte-veri-operatoru.md) | Sahte veri operatörü yalnızca ad ve e-postada; ad parça parça eşlenir, cinsiyet korunur; sözcük olmayan ad listeleri; girdideki sahte değer kaçışa girer; numaralar dışarıda |
| [0034](0034-altin-set-etiketlerinin-onayi.md) | Altın set v0'ın etiketleri üreticinin, 50 belgelik örneklemle denetlendi; v1'de etiketleme iş akışı, uyuşmazlıklar ve %10 örneklem insanca okunur, ikinci etiketleyiciyle 100 belgede uyum ≥ 0,85 span F1 |
| [0035](0035-bagimsiz-geri-yerlestirme-seti.md) | Kapı 2'nin geri yerleştirme sayısı bağımsız sette (`restore-blind-v0`) bir kez ölçülür: yerel LLM'in gerçek yanıtları, iki model ailesinin yazdığı beklenen çıktılar, uyuşmazlıkta proje sahibi; set mühürlenir. Uygulamada kararların çoğunu sayım kuralı ve üçüncü bir model verdi |
| [0036](0036-ince-ayarli-modelin-yayini.md) | İnce ayarlı model `mahrem-ai/gliner2.5-mahrem-tr-v1` olarak yayınlanır: ölçülen modelin kendisi, PyTorch ve ONNX, Apache-2.0; eğitim verisi `datasets/train-v1/`'de; altın setin değerleriyle yeniden eğitilmez |
| [0037](0037-ner-calisma-zamani-ve-model-edinme.md) | NER'in çalışma zamanı: `ort` `load-dynamic` ile (ONNX Runtime çalışırken yüklenir, Python'da `onnxruntime` paketinden), `tokenizers` C kütüphanesiz; grafik `null_logits`'i de verir; ön işleme ve çözme gliner2'ye birebir; kütüphane ağa çıkmaz, Python'da `mahrem[ner]` sabit SHA'yla indirir |
| [0038](0038-etiketleme-kaynaklarin-birlestirilmesi.md) | Etiketleme iş akışında aday yer tutuculardır, öteki kaynaklar adayı sınar; adaydaki span'i bir kaynağın bulamaması uyuşmazlık değildir; tekrar ve sözlük zayıf kaynaktır; NER tahmin dosyası olarak gelir; araç `mahrem-datagen label` |
| [0039](0039-baglac-ve-soru-eki-uyumu.md) | Geri yerleştirmede değerden sonra ayrı yazılan `de`/`da` ve `mı`/`mi`/`mu`/`mü` de uyuma girer; yalnızca ünlü değişir; eksiz kişi adından sonra büyük harfli sözcükten önceki `de` kalır |
| [0040](0040-bagimsiz-set-uc-yazar-ve-sayim.md) | İkinci bağımsız geri yerleştirme seti (`restore-blind-v1`): beklenen metni üç model ailesi yazar, en az ikisinin aynı yazdığı metin alınır; üçü de ayrışan vaka proje sahibinin, kararsız kalan geçmemiş sayılır; çözülmeyen sayısını araç hesaplar; örneklem okuması yok |

# 0029: Ön ayarlar ve değer listeleri

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

[0028](0028-politika-eylemleri-ve-belirsizlik-bandi.md) politika modelini kurdu ve tek ön ayarı tanımladı: `kvkk-varsayılan`. PRD üç ön ayar istiyor (DX-02): `kvkk-varsayılan`, `kvkk-katı`, `log-temizleme`. Öteki ikisinin içeriği tanımlı değildi; m.6 özel nitelikli verilerinin bu ön ayarlardaki varsayılan eylemi açık bir soruydu. Bu kararları proje sahibi verdi.

Politika yalnızca etikete bakıyordu. Bazı değerler ise etiketten bağımsız olarak ele alınmalı:

- Şirketin kendi çağrı merkezi numarası ya da test kimlik numarası maskelenmemeli.
- İç proje adları ya da kod adları hiçbir tanıyıcının bulamayacağı değerlerdir, ama maskelenmeli.

## Karar

- **`kvkk-katı`:**
  - m.6'nın 10 etiketi `engelle`. Kesin bulunan m.6 değeri mesajı durdurur.
  - Öteki etiketler `maskele`.
  - Bütün kurallarda eşik 0,5, bant 0,2'den başlar. Bant engellemeyi tetiklemediği için bantta kalan m.6 değeri maskelenir.
- **`log-temizleme`:**
  - m.6 dahil her etiket `maskele`; hiçbir şey engellenmez. Log satırı reddedilmez, temizlenir.
  - Eşik 0,5, bant 0,2'den.
  - Bugün `kvkk-varsayılan`'dan yalnızca bantla ayrılıyor. Anahtarlı hash gelince bu ön ayar onu kullanacak.
- **İzin listesi:**
  - Listedeki değer hiçbir etikette maskelenmez.
  - Etiket kuralından özeldir: kuralı `engelle` olan bir etiketin değerini de geçirir.
  - Karşılaştırma oturumdaki normalleştirmeyle yapılır ([0019](0019-etiket-bicimi-ve-numaralandirma.md)): `0850 000 00 00` ile `08500000000` aynı telefondur.
- **Engel listesi:**
  - Değer bir etiketle verilir. Tanıyıcı bulmasa da her mesajda aranır ve etiketinin eylemini alır: `maskele` ise maskelenir, `engelle` ise mesaj durur.
  - Arama, oturumun bildiği değerlerin aramasıdır ([0026](0026-oturum-bildigi-degerleri-arar.md)): numaralar her aralıkla, metinler her harf büyüklüğünde ve yalnızca sözcük sınırında bulunur.
  - Aranamayan değer politika kurulurken hata verir: 3 karakterden kısa metin, 5 harf ve rakamdan kısa numara ya da yaş. Sessizce yok sayılsaydı politika yazarı değerin korunduğunu sanardı.
- **Listeler birbirini tutmalı:** Aynı değer iki listede birden olursa politika kurulurken hata verir.
- **Listelerdeki değerler hiçbir çıktıya yazılmaz:**
  - Hata mesajları yalnızca etiketi verir.
  - `Policy`'nin Rust `Debug` çıktısı ve Python `repr`'i yalnızca değer sayısını verir.
  - Engel listesi, tanımı gereği hassas değerler içerir.
- **Python:** `Policy(..., allow=[...], deny={etiket: [...]})`. Bir ön ayarı listelerle birleştirmek politika dosyasıyla gelecek. Rust'ta `Policy::preset(...)?.with_allowed(...)` ile yapılabilir.

## Reddedilenler

- **`kvkk-katı`'da m.6'nın bir kısmını engellemek** (sağlık, cinsel hayat, ceza kaydı, biyometrik ve genetik veriler engellenir, gerisi maskelenir): KVKK m.6 bu kategoriler arasında bir ayrım yapmaz; ayrım bizim yorumumuz olurdu.
- **`kvkk-katı`'da m.6'yı daha düşük eşikle maskelemek:** Mesaj hep giderdi ve bağlam LLM'e ulaşırdı ("hastalığım <SAĞLIK_1>"). Katı ön ayardan beklenen bu değil.
- **`kvkk-katı`'da eşiği düşürmek** (0,4): Engelleme daha çok yanlış alarmla tetiklenirdi. Bant genişletmek, mesajı durdurmadan daha çok değeri maskeler.
- **`log-temizleme`'yi operatörler gelene kadar ertelemek:** Log temizleme bugün de maskelemeyle yapılabiliyor.
- **`log-temizleme`'de m.6 içeren satırı düşürmek:** Satırı düşürmek, logu yazan tarafın işidir; ön ayar temizler.
- **Engelin izin listesini yenmesi:** İzin listesindeki değeri politika yazarı tek tek yazar. Etiket kuralından daha özeldir.
- **Engel listesinin her zaman engellemesi:** Liste "bu değeri her zaman bul" anlamına gelir. Ne yapılacağına etiket kuralı karar verir; böylece eylemin tek bir kaynağı olur.

## Sonuç

- `Policy::preset` üç ön ayarı da tanır.
- Açık bölümde 681 belgenin 237'si m.6 değeri içeriyor. Bütün span'ler verilirse `kvkk-katı` bu 237 belgeyi (%34,8) engeller. Altın set her etikete, nadir özel nitelikli kategoriler dahil, en az bir span sayısı veriyor ve yüksek riskli belge için alt sınır koyuyor ([composition.md](../gold-set/composition.md)). Bu yüzden m.6 sette gerçek trafikte olduğundan daha sık geçer; gerçek trafikte oran daha düşük olmalı. Yine de `kvkk-katı`, m.6'nın sık geçtiği alanlarda (sağlık, insan kaynakları) mesajların önemli bir kısmını durdurur. Bu ön ayarın bedeli budur.
- Bugün m.6'yı yalnızca dışarıdan verilen span'ler buluyor. `kvkk-katı`'nın engellemesi model katmanı gelince yaygınlaşacak.
- Bant 0,2'den başlasa da bugün 0,2–0,3 arasında skor veren tanıyıcı yok.
- Politika dosyası (YAML) ve `mahrem policy check` sonraki işe kaldı.

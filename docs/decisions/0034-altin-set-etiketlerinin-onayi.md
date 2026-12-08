# 0034: Altın set etiketlerinin onayı: v0 örneklemle denetlendi, v1 etiketleme iş akışından geçer

Durum: kabul edildi
Tarih: 2026-12-08

## Bağlam

[0006](0006-acik-veri-setleri.md) altın sete yalnızca insan onaylı etiket girmesini istiyor. Onayı da pull request incelemesi sayıyor. PRD daha fazlasını istiyor:

- belgeler mevcut modellerle ön etiketlenir ve elle kontrol edilir;
- açık bölümün bir kısmını gönüllü ikinci bir etiketleyici yeniden etiketler, hedef uyum ≥ 0,85 span F1;
- araç Argilla'dır.

Altın set v0'da etiketler üreticinin yer tutucularından geldi. Proje sahibi rastgele 50 belgelik bir örneklem okudu; ikinci etiketleyici yoktu. Örneklemin yakalamadığı eksikler sonradan çıktı:

- Açık bölümün 15 belgesinde 25 değer etiketsiz kaldı. Bunlar modelin yer tutucu kullanmadan metne kendisi yazdığı IP, MAC ve seri numaraları ([ölçüm](../../reports/gold-v0-patterns/README.md)).
- `gold-v0-001299`'da model e-posta yer tutucusunun ardına `.com` yazdı. Metin `…@example.com.com` diye okunuyor ve iki e-posta span'i son `.com`'dan önce bitiyor.

Belgeler ise v0'ı "human-verified" diye anlatıyordu.

## Karar

- **v0 olduğu gibi adlandırılır.** Etiketler üreticinindir ve 50 belgelik bir örneklemle denetlendi. v0 ile alınan sayılar geliştirme sayısıdır.
- **v1'de her etiket etiketleme iş akışından geçer** (ROADMAP v0.5):
  - Yer tutucular, tanıyıcılar, NER ve sözlükler her belgede çalışır.
  - Kaynaklar uyuşmazsa yerel LLM bir öneri yazar. Kararı insan Argilla'da verir.
- **İnsanın okuduğu belgeler:**
  - Kaynakların uyuşmadığı her belge.
  - Uyuşan belgelerden her bölümde rastgele %10. Bu örneklemde etiketi hatalı belgelerin oranı sürüm raporuna yazılır. Oran %2'yi geçerse o bölümün bütün belgeleri okunur.
- **İkinci etiketleyici açık bölümden 100 belge etiketler.** Belgeler metin türüne göre seçilir ve etiketleyici ön etiketleri görmez, çünkü görürse uyum yapay olarak yükselir.
  - Uyum `mahrem-bench score` ile ölçülür. İkinci etiketleyicinin span'leri tahmin dosyası biçimine çevrilir. F1, raporun birebir precision ve recall değerlerinden hesaplanır.
  - Uyum 0,85'in altındaysa yönerge düzeltilir ve uyuşmazlıklar listelenir.
- **Gönüllü bulunamazsa v1 beklemez.** Sürüm raporu uyumun ölçülmediğini yazar ve set "insan onaylı" diye anlatılmaz.
- **Kapalı bölüm yalnızca durduğu makinede onaylanır.** Onayı proje sahibi verir. Metni o makineden çıkmaz ve ikinci etiketleyiciye gitmez ([0007](0007-altin-set-kompozisyonu.md)).

## Reddedilenler

- **Her belgeyi elle okumak (PRD'nin sözü):** v1'de bölüm başına en az 1.000 belge var. Proje sahibinin kapasitesi elle yazılmış belgelerde de yetmedi ([0015](0015-v0-elle-yazilmis-belge-yok.md)). Uyuşan belgelerdeki hata oranını örneklem ölçer, eşik aşılırsa okuma tamamlanır.
- **Ön etiketleri ikinci etiketleyiciye göstermek:** Daha hızlı, ama etiketleyici ön etiketi düzeltmek yerine çoğu zaman kabul eder. Ölçülen, iki insanın uyumu değil ön etiketin kabul oranı olur.
- **İkinci etiketleyici olarak başka bir LLM:** Uyum bir insanın yönergeyi nasıl okuduğunu ölçmek içindir. Bir LLM, iş akışındaki kaynaklardan biri olabilir; ikinci etiketleyici olamaz.
- **v0'ı yeniden etiketlemek:** v0 ile model kararı alındı ve ince ayarın seçim protokolü yazıldı. Etiketleri değişirse eski raporlar karşılaştırılamaz. Bilinen eksikler v0'ın README'sinde ve raporlarda yazılı kalır.

## Sonuç

- README, altın set formatı ve veri setleri sayfası etiketin kaynağını doğru yazar.
- 0006'nın insan onayı maddesi bu kayıtla değişti; o kaydın geri kalanı geçerli.
- Sürüm raporları üç şeyi yazar: etiketin kaynağı, örneklemdeki hata oranı ve uyum (ya da ölçülmediği).

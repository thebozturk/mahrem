# 0038: Etiketleme iş akışında kaynaklar nasıl birleştirilir

Durum: kabul edildi
Tarih: 2026-12-25

## Bağlam

[0034](0034-altin-set-etiketlerinin-onayi.md) "kaynaklar uyuşmazsa belgeyi insan okur" diyor, ama uyuşmayı tanımlamıyor. Kaynaklar eşit değil: tanıyıcılar yalnızca numaraları bulur, NER kapalı bölümde belgelerin yaklaşık onda birinde en az bir değeri kaçırır ([rapor](../../reports/finetune-gold-v0/README.md)), yer tutucudan gelen span ise yapım gereği oradadır.

## Karar

- **Aday yer tutuculardır; öteki kaynaklar adayı sınar.** Uyuşmazlık beş türdür: adayda olmayan değer (`eksik`, skoru düşükse `bant`), farklı sınır, farklı etiket ve span'e yapışık metin ([kılavuz](../labeling.md)).
- **Adaydaki span'i bir kaynağın bulamaması uyuşmazlık değildir.** Sayılsaydı belgelerin en az onda biri yalnızca NER'in kaçırdıkları yüzünden okunurdu.
- **Tekrar ve sözlük zayıf kaynaktır:** adayda olmayan değeri önerir. Bir aday span'ine değen bulgusu atılır; aynı etiketli aday span'ini içine alan daha uzun bulgu sınır uyuşmazlığıdır.
- **Belirsizlik bandı yalnızca tanıyıcılarındır.** Tahmin dosyasındaki span modelin kendi eşiğini geçmiştir; tanıyıcının eşiği ona uygulanmaz.
- **Kaynaklar tahmin dosyasıdır.** NER iş akışına bağlanmaz; `mahrem-bench predict` ya da başka bir aracın çıktısı adıyla verilir. Tanıyıcılar, tekrar ve sözlük süreç içinde çalışır.
- **Elle yazılmış belgenin adayı yoktur; hepsi okunur.**
- **Araç `mahrem-datagen label` altındadır.** Harness, LLM istemcisi ve karar formu deseni oradadır.
- **Kurallar yalnızca altın set v0'ın açık bölümünde ayarlanır.** v1'in adayı üretildikten sonra kural değişmez; değişirse sürüm raporuna yazılır.

## Reddedilenler

- **Her kaynağın her span'de uyuşmasını istemek:** Okuma yükü NER'in recall'una bağlanır ve yapım gereği doğru olan span'ler yeniden okunur. Bu span'lerdeki etiket ve bağlam uyumsuzluğunu %10'luk örneklem ölçer.
- **Ayrı bir `mahrem-label` crate'i:** İlk kullanan ihtiyaç tek; modül yeter.
- **NER'i süreç içinde çalıştırmak:** `mahrem-datagen`'e ONNX Runtime bağımlılığı getirir ve yalnızca Mahrem'in modelini kaynak yapar. Tahmin dosyasıyla başka aileden bir model de kaynak olur.
- **Çekirdeğin değer listelerini dışarı açmak:** Yayımlanan API büyür. Sözlük setin kendi değerlerinden, verilen listelerden ve çekirdeğin zaten açık olan ad denetiminden kurulur.

## Sonuç

- v0'ın açık bölümünde, NER'siz: 681 belgenin 31'i uyuşmazlık. v0'da örneklemin kaçırdığı bilinen eksikler yakalanıyor.
- Tanıyıcının bilinen yanlış etiketleri (hesap numarasını telefon sanması) uyuşmazlık olarak çıkar ve okunur.
- Adayın span'leri ile NER aynı modelin eğitim verisinden bağımsız değildir; NER'in sistematik kaçırdığı bir değer türü, tanıyıcı ve sözlük de bulamazsa görünmez. Bunu ikinci etiketleyici uyumu ölçer.

# 0020: Ek yer tutucunun dışında kalır, geri yerleştirmede okunuşa göre yeniden çekimlenir

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

LLM eki yer tutucuya göre seçer (`<KİŞİ_1>'in`). Gerçek değer ise başka bir ek isteyebilir (`Ayşe'nin`). Bu konudaki iki gereksinim:

- FR-07: maskelemede ek korunur.
- FR-08: geri yerleştirmede ek gerçek değerin son sesine göre çekimlenir; yabancı adlarda okunuşa göre (`Mike'ın`).

Veri üretiminde eki denetleyen bir modül (`mahrem-datagen`'de `harmony.rs`) zaten vardı.

## Karar

- **Maskelemede ek dışarıda kalır.** Dışarıdan verilen aralık kesme işaretinden sonra bir ek içeriyorsa (`Ahmet'in`), ek aralıktan çıkarılır.
- **Geri yerleştirmede ek yeniden kurulur.** Ek, yer tutucudan sonra kesme işaretiyle (altı farklı kesme işareti tanınır) ya da parantezin hemen ardından gelen harflerdir. Kesme işareti LLM'in yazdığı gibi kalır; hiç yoksa `'` eklenir.
- **Ekin uyacağı ses okunuştan gelir:**
  - Rakamla biten değerde son rakam grubu sesli okunur (`40` → *kırk*).
  - Kısaltmada harfin adı kullanılır.
  - Okunuş sözlüğündeki adlarda sözlükteki okunuş kullanılır (`Mike` → *mayk*, `Kemal` ince *l*).
  - İyelik ekli tamlamayla biten kurum adları zamir *n*'si alır (`Ege Koleji'nde`).
- **En az değişiklik:** Ek, değerin geçerli okunuşlarından birine uyuyorsa değiştirilmez (`A.Ş.'ne` ve `A.Ş.'ye` ikisi de kalır).
- **Tek kod:** `harmony.rs` çekirdeğe `suffix` modülü olarak taşındı. `fits`, `reinflect`'ten türetilir; veri üretimi ile geri yerleştirme aynı kuralları kullanır.
- **Sözlük seti geçmek için büyütülmez.** Geri yerleştirme setindeki *Brooke*, *Blake*, *Wade*, *Clive* ve *Shane* sözlüğe bilerek alınmadı. Okunuşu yazımdan tahmin eden bir kural gelene kadar bu adlar yazıma göre çekimlenir.

## Reddedilenler

- **Uysa bile eki her zaman yeniden yazmak:** Doğru yazılmış iki biçimden birini bozar.
- **LLM'den ek yazmamasını istemek:** Türkçe metin eksiz kurulamaz ve modeller bu talimata güvenilir biçimde uymaz.
- **Morfolojik çözümleyici bağımlılığı:** Büyük bir bağımlılık getirir ve çoğu JVM ister. Bize yalnızca son ses ve ek kuralları lazım.
- **Okunuşu yazımdan tahmin etmek (g2p):** Bu işin kapsamı dışında; ileride aday.

## Sonuç

Sözlükte olmayan yabancı adlar yanlış ek alabilir (*Brooke'nin*); sözlüğün bakımı gerekir. [İlk ölçüm](../../reports/restore-v0/README.md): 535/539. Geçmeyen dört vaka, sözlüğe bilerek alınmayan adlardır.

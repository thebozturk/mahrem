# 0014: Plan ve bölme tohumları kapalı bölüm açılana kadar gizlidir

Durum: kabul edildi
Tarih: 2026-12-02

## Bağlam

Kapalı bölüm hiç yayımlanmasa da üretimin girdileri açıksa yeniden üretilebilir. Kod, prompt'lar ve senaryolar repoda; model ve örnekleme ayarları köken kaydında. Her belgenin planı, LLM isteğinin tohumu ve sahte değerleri plan tohumundan türer. Plan tohumunu bilen, kapalı bölümün planlarını ve değerlerini birebir, metinlerini büyük olasılıkla aynen üretir. Plan tohumu `run.json`'a, bölme tohumu rapora düz metin olarak yazılıyordu; [kompozisyon](../gold-set/composition.md) bölme tohumunun sürümle yayımlanacağını söylüyordu.

## Karar

- **Plan tohumu ve bölme tohumu, kapalı bölüm açılana kadar gizlidir.** Her sürümde yalnızca SHA-256 özetleri taahhüt olarak yayımlanır; bölüm açılınca tohumlar yayımlanır ve özetle doğrulanır. Kapalı bölümün özeti eskisi gibi yayımlanır.
- **Tohum yüksek entropilidir** (`openssl rand -hex 32`); kısa bir tohum özetinden bulunur. `build` 32 karakterden kısa bölme tohumunu reddeder.
- **`run.json` tohumu değil `seed_sha256`'yı yazar.** Plan özeti (`plan_hash`) değişmez; çalıştırmalar kaldığı yerden sürer.
- **`build` tohumu dosyadan okur** (`--seed-file`) ve rapora yalnızca özetleri yazar.
- **Senaryolar açık kalır.** Açık bölümde olmayan gruplar kapalı bölümün senaryolarıdır. Bu dağılımı verir, metni vermez; dağılımı açık bölüm zaten gösterir. Kapalı bölüm yenilenirken yeniden değerlendirilir.

Bu kayıt [0007](0007-altin-set-kompozisyonu.md)'deki bölme kuralını değiştirmez; [0008](0008-harness.md)'deki "köken tohumu içerir" maddesini özetle sınırlar.

## Reddedilenler

- **Kapalı bölüm için ayrı, gizli senaryolar:** İki bölüm farklı dağılımlardan gelir; açık ile kapalı arasındaki fark kirlenmeyle senaryo farkını karıştırır (0007'ye aykırı).
- **Yalnızca bölme tohumunu gizlemek:** Kapalı grupların listesi açık bölümden zaten çıkar; yeniden üretimi plan tohumu sağlar.
- **Tohumu komut satırında vermek:** Kabuk geçmişine ve süreç listesine düşer.

## Sonuç

Kapalı bölüm açılana kadar bölmenin kurala uygunluğu dışarıdan doğrulanamaz; taahhüt, tohumun sonradan seçilmediğini kanıtlar. Plan dosyası ve tohum dosyası kapalı bölümle aynı özenle saklanır; `runs/` ve `*.seed` git'in yok saydığı yollardır.

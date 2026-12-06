# Durum

Bu dosya "nerede kaldık" sorusunun cevabıdır. Kısa kalır ve her iş bitiminde üzerine yazılır; geçmiş `git log`'dadır, büyük plan [ROADMAP.md](ROADMAP.md)'dedir.

Son güncelleme: 2026-12-06

## Aşama

**Hazırlık** (ölçüm ve veri). Çıkış kapısı: model kararı.

## Son biten

- Altın set v0'ın plan ve bölme tohumunun SHA-256 özetleri `build`'den önce yayımlandı ([taahhüt](docs/gold-set/composition.md#commitments))
- Veri üretimi: prompt yer tutucunun yerine yalnızca değerin geldiğini, "adres", "numara" gibi sözcüklerin ve eklerinin dışarıda kaldığını söyler (`{E_POSTA_1} adresine`); model yer tutucuyu "adres" gibi çekiyordu (`'e`, `'den`, `'ime`). Ek örneği yalnızca kişi adıyla verilir
- Veri üretimi: `ek-uyumsuz` gerekçesi yer tutucuyu ve eki yazar; eke uyan değer metinde zaten geçiyorsa `deger-cakismasi` ayrı sayılır. Prompt'un son satırı planın bütün yer tutucularını yeniden sayar
- Üretim prompt'unda yalnızca planın kendi yer tutucuları geçer: yer tutucu kuralları system prompt'tan kullanıcı mesajına taşındı, sabit örnek adlar (`{KİŞİ_1}`) kalktı; yer tutucusuz planda yer tutucudan söz edilmez
- Veri üretiminde ret gerekçesi bilinmeyen ya da eksik yer tutucunun adını da yazar (`bilinmeyen-yer-tutucu TARİH_1`); üretim modelinin yüksek ret oranının teşhisi için
  - Latin dışı harf (Çince, Kiril …) içeren metin `yabanci-alfabe` gerekçesiyle reddedilir
- Tohumların gizliliği ([karar 0014](docs/decisions/0014-tohumlarin-gizliligi.md)): plan ve bölme tohumu kapalı bölüm açılana kadar gizli, yalnızca SHA-256 özetleri yayımlanır
  - `run.json` ve `build` raporu tohum yerine özetini yazar; `build` tohumu dosyadan okur (`--seed-file`), 32 karakterden kısa tohumu reddeder
- İlk yayın v0.0.1: [`mahrem`](https://pypi.org/project/mahrem/) PyPI'de, [`mahrem-core`](https://crates.io/crates/mahrem-core) crates.io'da, [GitHub Release](https://github.com/thebozturk/mahrem/releases/tag/v0.0.1)
  - Yayın akışı ([karar 0013](docs/decisions/0013-yayin-akisi.md)) TestPyPI provası ve gerçek yayınla uçtan uca denendi
  - Sonraki sürümler yalnızca etiketle çıkar; adımlar CONTRIBUTING'de
- Daha önce: benchmark CLI (`mahrem-bench`), yapısal tanıyıcılar (`analyze`), veri üretimi hattı, sahte değer üreticileri, harness ve LLM istemcisi, altın set kompozisyonu, zor örnekler seti, yönerge 0.2.0, altın set şeması

## Sıradaki

1. Altın set v0: LLM'in yazdığı bölüm ayrı makinede üretiliyor (1.400 örneklik plan); iki tohumun özeti [taahhüt edildi](docs/gold-set/composition.md#commitments). `build` elle yazılmış belgeleri bekliyor
2. Elle yazılmış belgeler: her bölüm için en az 50 (proje sahibi yazar)
3. İlk açık rapor: altın set v0 gelince `mahrem-bench` ile açık ve kapalı bölüm
4. Etiketleme iş akışı: tanıyıcılar, NER ve sözlükler; uyuşmazlıkta yerel LLM; Argilla

## Yarım kalan iş

Altın set v0: LLM'in yazdığı bölüm üretiliyor. Elle yazılmış belgeler ve ardından `build` (bölme, kompozisyon raporu) bekleniyor.

## Açık sorular

- `mahrem-llm` yalnızca `http` konuşuyor. TLS ilk uzak uçla (gateway) gelecek; `reqwest`'in TLS kökleri CDLA-Permissive-2.0 lisanslı, izin listesinde değil.

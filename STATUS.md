# Durum

Bu dosya "nerede kaldık" sorusunun cevabıdır. Kısa kalır ve her iş bitiminde üzerine yazılır; geçmiş `git log`'dadır, büyük plan [ROADMAP.md](ROADMAP.md)'dedir.

Son güncelleme: 2026-12-07

## Aşama

**Hazırlık** (ölçüm ve veri). Çıkış kapısı: model kararı.

## Son biten

- Altın set v0: açık bölüm [`datasets/gold-v0/`](datasets/gold-v0/README.md) altında (681 belge); kapalı bölüm 603 belge, özeti `32a844611ea6185b0a71168ad35e242effe33f641c2329e6e1b9daa3d3f95234`. LLM'in yazdığı 1.400 örnekten 1.284'ü kabul
  - Elle yazılmış belge yok ([karar 0015](docs/decisions/0015-v0-elle-yazilmis-belge-yok.md)). Dört metin türü sapması kabul edildi: müşteri hizmetleri açıkta %22, kapalıda %37,5; kapalıda Form %4,6, Log %1,8. Bölme senaryo grubuyla yapıldığı için ek üretim bunları düzeltmez
  - Plan ve bölme tohumunun SHA-256 özetleri `build`'den önce yayımlandı ([taahhüt](docs/gold-set/composition.md#commitments))
  - İlk `build` gerçek sağlayıcı alan adlı e-postalar yüzünden geri çekildi, özeti `ccbc3ab1…` geçersiz. Aynı tohumlarla yeniden üretildi; metinler aynı çıktı, yalnızca doldurulan değerler değişti
- Sahte e-posta adresleri yalnızca `example.com` alan adında üretilir ([karar 0016](docs/decisions/0016-sahte-eposta-example-com.md)): addan türeyen adres gerçek bir sağlayıcıda birine ait olabilir ve açık bölümde özel nitelikli veriyle yan yana yayımlanacaktı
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

1. İlk açık rapor: `mahrem-bench` ile açık ve kapalı bölüm
2. Etiketleme iş akışı: tanıyıcılar, NER ve sözlükler; uyuşmazlıkta yerel LLM; Argilla
3. Veri üretimi, v1'den önce: yer tutucunun hemen ardından harf ya da `.harf` gelen metin reddedilir (`gold-v0-001299`'da `…@example.com.com`)

## Yarım kalan iş

Yok.

## Açık sorular

- Metin türü başına senaryo az olunca (müşteri hizmetlerinde 16) türlerin payı iki bölüme dengesiz dağılıyor. Bölüm başına 1.000 belgeye çıkarken senaryo sayısı artırılmalı mı?
- `mahrem-llm` yalnızca `http` konuşuyor. TLS ilk uzak uçla (gateway) gelecek; `reqwest`'in TLS kökleri CDLA-Permissive-2.0 lisanslı, izin listesinde değil.

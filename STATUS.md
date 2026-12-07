# Durum

Bu dosya "nerede kaldık" sorusunun cevabıdır. Kısa kalır ve her iş bitiminde üzerine yazılır; geçmiş `git log`'dadır, büyük plan [ROADMAP.md](ROADMAP.md)'dedir.

Son güncelleme: 2026-12-07

## Aşama

**Hazırlık** (ölçüm ve veri). Çıkış kapısı: model kararı. v0.5'in NER'den bağımsız geri yerleştirme çekirdeği öne alındı ve bitti.

## Son biten

- Geri yerleştirme çekirdeği ([kılavuz](docs/masking.md); kararlar [0019](docs/decisions/0019-etiket-bicimi-ve-numaralandirma.md), [0020](docs/decisions/0020-ek-cekimi.md), [0021](docs/decisions/0021-bozuk-etiket-ve-kacis.md)):
  - `Session`: `mask`, `mask_with`, `unmask`. Python'da `mahrem.session()` ve `mahrem.mask()`.
  - Tespit yalnızca yapısal; ad, adres ve kurum span olarak verilir. Tek operatör etiket. Eşleme yalnızca bellekte.
  - Ek koruması ve okunuşa göre ek uyumu. Çevrilen ve bozulan yer tutucular çözülür, uydurulanlar sayılır. Girdideki yer tutucular kaçışa girer.
  - `harmony.rs`, çekirdeğe `suffix` olarak taşındı; veri üretimi aynı kodu kullanır.
  - `Label` ve `Entity` `#[non_exhaustive]` oldu. Bu kırıcı bir değişiklik; CHANGELOG'da yazılı.
- Geri yerleştirme seti v0 ([`datasets/restore-v0/`](datasets/restore-v0/README.md)): 539 vaka, motordan önce commit'lendi.
  - [İlk ölçüm](reports/restore-v0/README.md): **535/539 (%99,3)**. Sonrasında düzeltme yapılmadı.
  - **Kapı 2'nin geri yerleştirme ölçütü (≥ %99) sağlandı.** Geçmeyen 4 vaka, sözlüğe bilerek alınmayan yabancı adlar.
  - Bu bir geliştirme sayısıdır: set ve motor aynı yazardan (LLM) çıktı.
  - `mahrem-bench restore` raporu yazar. Rust ve Python testleri sonucu bu raporla karşılaştırır. API sözleşmesi `conformance/session.jsonl`'da (14 vaka).
- [Aday modeller altın set v0'da ölçüldü](reports/candidates-gold-v0/README.md): yedi hazır model, tek başına ve yapısal tanıyıcılarla birlikte; bütün etiketlerde sızıntısız belge oranı. Adaptör: `tools/candidates/predict.py`
  - En iyi tek aday GLiNER2.5 KVKK TR (newmindai): yapısal tanıyıcılarla kapalı bölümde %49,8. BERTurk KVKK NER (btniq) ile birlikte %65,0; Kapı 2 %80 istiyor
  - İngilizce ya da Türkçesiz çok dilli modeller (OpenAI Privacy Filter, GLiNER2-PII) %23–28'de; Presidio'nun varsayılan kurulumu Türkçe sözcükleri kişi adı sanıyor
  - En zayıf alan KVKK m.6 özel nitelikli kategoriler: en iyi aday %38–44 koruyor
- Sürüm 0.1.0 hazır: `Cargo.toml`, CHANGELOG ve paket sayfaları. Yayın etiketle başlar.
- Kapı 1 geçildi ([karar 0017](docs/decisions/0017-vkn-ve-yaziyla-numaralar.md), [ikinci rapor](reports/gold-v0-structural-2/README.md)): yapısal korunma kapalı bölümde %99,5, açıkta %100. Kalan yanlış etiketler:
  - 5 ile başlayan 10 haneli hesap numarası telefon sanılıyor;
  - checksum'ı tutan hesap numarası VKN sanılıyor;
  - kapalı bölümde 2 IBAN kaçıyor, içine bakılmadı.
- Altın set v0: açık bölüm [`datasets/gold-v0/`](datasets/gold-v0/README.md) altında (681 belge); kapalı bölüm 603 belge, özeti `32a844611ea6185b0a71168ad35e242effe33f641c2329e6e1b9daa3d3f95234`.
  - Elle yazılmış belge yok ([karar 0015](docs/decisions/0015-v0-elle-yazilmis-belge-yok.md)).
  - Metin türü sapmaları kabul edildi; ayrıntı [composition.md](docs/gold-set/composition.md)'de.
- Daha önce:
  - ilk yayın v0.0.1 ve yayın akışı ([karar 0013](docs/decisions/0013-yayin-akisi.md));
  - sahte e-postalar yalnızca `example.com` ([karar 0016](docs/decisions/0016-sahte-eposta-example-com.md));
  - tohumların gizliliği ([karar 0014](docs/decisions/0014-tohumlarin-gizliligi.md));
  - benchmark CLI, yapısal tanıyıcılar, veri üretimi hattı, harness ve LLM istemcisi;
  - altın set şeması ve yönerge 0.2.0.

## Sıradaki

1. Model kararı (Hazırlık'ın çıkış kapısı): hazır model, ince ayar ya da yeni model; [aday raporu](reports/candidates-gold-v0/README.md) dayanak.
2. Etiketleme iş akışı: tanıyıcılar, NER ve sözlükler çalışır; uyuşmazlıkta yerel LLM karar verir; araç Argilla.
3. Veri üretimi, v1'den önce: yer tutucunun hemen ardından harf ya da `.harf` gelen metin reddedilir (`gold-v0-001299`'da `…@example.com.com`).
4. Bir sonraki sürümde paket sayfaları (`crates/mahrem-core/README.md`, `crates/mahrem-py/README.md`) oturumu anlatmalı. Şimdilik yalnızca 0.1.0'ı anlatıyorlar.

## Yarım kalan iş

- `feat/geri-yerlestirme` dalının PR'ı açılmadı. Geri yerleştirme setinin beklenen çıktıları, PR'da anadili Türkçe biri tarafından okunmalı.
- v0.1.0: etiket ve yayın onayı proje sahibinde ([sürüm çıkarma](CONTRIBUTING.md#sürüm-çıkarma)).

## Açık sorular

- Bir değer yalnızca verilen ya da bulunan span'de maskelenir. Oturumun önceden maskelediği bir değer sonraki mesajda span'siz geçerse açıkta kalır. Oturum, bildiği değerleri metinde ayrıca aramalı mı?
- Sözlükte olmayan yabancı adların okunuşu yazımdan nasıl tahmin edilmeli: kuralla mı, küçük bir modelle mi?
- Metin türü başına senaryo az olunca (müşteri hizmetlerinde 16) türlerin payı iki bölüme dengesiz dağılıyor. Bölüm başına 1.000 belgeye çıkarken senaryo sayısı artırılmalı mı?
- `mahrem-llm` yalnızca `http` konuşuyor. TLS ilk uzak uçla (gateway) gelecek. Ancak `reqwest`'in TLS kökleri CDLA-Permissive-2.0 lisanslı ve bu lisans izin listesinde yok.

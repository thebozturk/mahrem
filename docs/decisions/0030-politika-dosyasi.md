# 0030: Politika dosyası YAML'dır, çekirdeğin dışında okunur

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

PRD bir YAML politika dosyası istiyor: kategori aç/kapa, eşik, operatör, izin ve engel listesi (FR-04). Dosya `mahrem policy check` ile doğrulanmalı (DX-02). Politika modeli ([0028](0028-politika-eylemleri-ve-belirsizlik-bandi.md)), ön ayarlar ve değer listeleri ([0029](0029-on-ayarlar-ve-deger-listeleri.md)) çekirdekte duruyor. Çekirdeğin çalışma zamanı bağımlılığı yok ([mimari](../architecture.md)). Bu kararın plan aşaması onaylandı; kütüphane seçimi uygulama sırasında değişti, gerekçesi aşağıda.

Bir politika dosyası iki şeyi taşır:

- **Kurallar:** eylem, eşik ve bant. Yanlış yazılırsa veri sızabilir; dosya bu yüzden sıkı doğrulanmalı.
- **Değer listeleri:** Engel listesi, tanımı gereği hassas değerler taşır. Bu değerler hata mesajlarına ve loglara yazılmamalı.

## Karar

- **Yeni crate `mahrem-policy`:** YAML metnini okur ve çekirdeğin `Policy`'sini kurar. Çekirdek bağımlılıksız kalır. CLI ve Python paketi bu crate'i kullanır; gateway de onu kullanacak.
- **Ayrıştırıcı `yaml-rust2`'nin olay akışı** (varsayılan özellikler kapalı). serde kullanılmaz:
  - **Skalerler yazıldığı gibi kalır.** Tırnaksız `08500000000` sayıya çevrilip baştaki sıfırını kaybetmez.
  - **Bütün hatalar Mahrem'in kendi Türkçe iletileridir** ve satır ile sütun verir. Yalnızca YAML sözdizimi hatası ayrıştırıcının İngilizce iletisini, Türkçe bir önekle taşır.
  - **Hata iletileri değer içermez:** Alan, etiket, eylem ve ön ayar adları yazılır; listelerdeki değerler hiçbir zaman.
- **Desteklenmeyen YAML:** Bunlar dosyada gerekmez; böylece takma adla büyüyen belge ("YAML bombası") de olamaz.
  - çapa ve takma ad (`&`, `*`);
  - etiket (`!!str`);
  - birden çok belge;
  - 1 MiB'tan büyük dosya;
  - 8 düzeyden derin yapı.
- **Şema, sürüm 1:**
  - **`version: 1`:** zorunlu.
  - **`preset`:** taban ön ayar; verilmezse `kvkk-varsayılan`.
  - **`default`:** tabanın varsayılan kuralını değiştirir. Ön ayarın kendi etiket kuralları korunur: `kvkk-katı`'da varsayılan eşik değişse de m.6 kuralları aynı kalır.
  - **`labels`:** Etiket başına bir eylem adı ya da `{action, threshold, uncertain_from}`. Yazılmayan alanlar etiketin o anki kuralından gelir: önce ön ayardan, sonra `default`'tan.
  - **`values`:** `allow` (değer listesi) ve `deny` (etiketten değer listesine).
  - **Sıkı doğrulama:** Bilinmeyen ya da iki kez yazılan alan hatadır.
  - **Uyarı:** Eylemi `izin` olan bir etiketin engel listesi etkisizdir; dosya yine geçerlidir ama uyarı verir.
- **`mahrem` CLI'ı (`mahrem-cli` crate'i):**
  - `mahrem policy check DOSYA` dosyayı doğrular ve çözülmüş kuralları yazar. Listelerdeki değerleri yazmaz, yalnızca sayılarını.
  - Hata biçimi `dosya:satır:sütun: ileti`.
  - Çıkış kodu: 0 geçerli, 1 geçersiz, 2 kullanım hatası. `-` standart girdiden okur.
  - PRD'deki öteki komutlar (`mask`, `unmask`, `explain`, `scan`) sonra aynı ikiliye eklenir.
- **Python:**
  - `Policy.from_yaml(text)` ve `Policy.load(path)`;
  - hata `mahrem.PolicyFileError` (`ValueError`'dan türer; `line`, `column` alanları var);
  - uyarılar `UserWarning`.
- **Conformance:** `conformance/policy-files.jsonl`. YAML metni JSON içinde durur, diğer conformance dosyaları gibi. Planda ayrı YAML dosyaları düşünülmüştü; tek dosya, vakaları Rust ve Python'un aynı biçimde okumasını kolaylaştırıyor.

## Reddedilenler

- **`serde-saphyr` (planın ilk seçimi):** Lisansı ve bağımlılıkları uygundu ama iki sorunu vardı:
  - Varsayılan hata çıktısı kaynak satırını gösteriyor.
  - serde'nin tür hataları değeri iletiye yazıyor: `deny: {PERSON: Ayşe Yılmaz}` yazıldığında ileti `invalid type: string "Ayşe Yılmaz", expected a sequence` olur.
  - Bunları önlemek için genel bir ağaç kurmak gerekiyordu, ama o zaman `deserialize_any` sayıları sayıya çeviriyor ve baştaki sıfırlar kayboluyor.
  - Olay akışı veren bir ayrıştırıcı iki sorunu birden çözüyor.
- **`serde_yaml`:** Bakımı bırakıldı; `unsafe-libyaml`'a dayanıyor.
- **`serde_yml`:** RustSec'te sağlam değil (unsound) olarak kayıtlı (RUSTSEC-2025-0068).
- **TOML ya da JSON:** PRD YAML istiyor (FR-04). Uyum ekipleri yorum satırı yazabilmeli; JSON'da yorum yok. TOML'da etiket başına iç içe kurallar daha az okunur.
- **Dosyayı çekirdekte okumak:** Çekirdeğe ilk çalışma zamanı bağımlılığı girerdi; `mahrem-core`'u kullanan herkes YAML ayrıştırıcıyı da derlerdi.
- **`default` değişince ön ayarın etiket kurallarını da değiştirmek:** `kvkk-katı`'nın m.6 kuralları sessizce değişirdi. Kurallar `labels` altında açıkça yazılır; `policy check` çözülmüş sonucu gösterir.

## Sonuç

- Python paketi YAML ayrıştırıcıyı da içerir. `yaml-rust2` ve bağımlılıkları (`hashlink`, `hashbrown`, `foldhash`, `arraydeque`) izin verilen lisanslı; `make deny` geçiyor.
- `mahrem-policy` ve `mahrem-cli` crates.io'ya yayımlanmaz (`publish = false`). `mahrem` ikilisinin dağıtımına sonra karar verilecek.
- FR-04'teki kategori aç/kapa, eylemlerle karşılanıyor (`izin` kapalıdır). Operatör seçimi henüz yok, çünkü tek operatör yer tutucu. Öteki operatörler gelince kurala bir `operator` alanı eklenecek; bu ekleme sürüm 1 şemasını kırmaz.
- Şemanın başvuru belgesi [docs/policy.md](../policy.md).

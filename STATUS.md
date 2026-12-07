# Durum

Bu dosya "nerede kaldık" sorusunun cevabıdır. Kısa kalır ve her iş bitiminde üzerine yazılır; geçmiş `git log`'dadır, büyük plan [ROADMAP.md](ROADMAP.md)'dedir.

Son güncelleme: 2026-12-07

## Aşama

**Hazırlık** (ölçüm ve veri). Çıkış kapısı: model kararı.

## Son biten

- [Aday modeller altın set v0'da ölçüldü](reports/candidates-gold-v0/README.md): yedi hazır model, tek başına ve yapısal tanıyıcılarla birlikte; bütün etiketlerde sızıntısız belge oranı. Adaptör: `tools/candidates/predict.py`
  - En iyi tek aday GLiNER2.5 KVKK TR (newmindai): yapısal tanıyıcılarla kapalı bölümde %49,8. BERTurk KVKK NER (btniq) ile birlikte %65,0; Kapı 2 %80 istiyor
  - İngilizce ya da Türkçesiz çok dilli modeller (OpenAI Privacy Filter, GLiNER2-PII) %23–28'de; Presidio'nun varsayılan kurulumu Türkçe sözcükleri kişi adı sanıyor
  - En zayıf alan KVKK m.6 özel nitelikli kategoriler: en iyi aday %38–44 koruyor
- Sürüm 0.1.0 hazır: `Cargo.toml`, CHANGELOG, paket sayfaları; ROADMAP'te v0.1 tamamlandı. Yayın etiketle başlar
- Yapısal tanıyıcılar ilk açık raporun kaçırdıklarına göre düzeltildi ([karar 0017](docs/decisions/0017-vkn-ve-yaziyla-numaralar.md)). [İkinci rapor](reports/gold-v0-structural-2/README.md): yapısal korunma kapalı bölümde %93,8 → **%99,5**, açıkta %100. **Kapı 1'in iki ölçütü de sağlandı** (yapısal recall %99, sızıntı baz çizgisi yayımlandı)
  - Yeni: yazıyla yazılmış numaralar, bağlamsız VKN varsayılan eşikte (0,5), noktayla gruplanmış numaralar, `+ 9 0`, Türkçe harfli e-posta, yerel kısmı "nokta"lı gizlenmiş e-posta. Tarihle başlayan dizi numara sayılmaz; telefon eşleşmesi satır sonunu aşıp tarihe taşımaz
  - Kurallar yalnızca açık bölüme ve zor örneklere bakılarak yazıldı; kapalı bölüm sonda bir kez ölçüldü. Kapalıda 2 IBAN hâlâ kaçıyor, içine bakılmadı
  - Kalan yanlış etiketler (precision): 5 ile başlayan 10 haneli hesap numarası telefon sanılıyor; checksum'ı tutan hesap numarası VKN sanılıyor
- [İlk açık rapor](reports/gold-v0-structural/README.md): baz çizgisi, yapısal korunma açıkta %94,4, kapalıda %93,8
- Altın set v0: açık bölüm [`datasets/gold-v0/`](datasets/gold-v0/README.md) altında (681 belge); kapalı bölüm 603 belge, özeti `32a844611ea6185b0a71168ad35e242effe33f641c2329e6e1b9daa3d3f95234`. LLM'in yazdığı 1.400 örnekten 1.284'ü kabul
  - Elle yazılmış belge yok ([karar 0015](docs/decisions/0015-v0-elle-yazilmis-belge-yok.md)). Dört metin türü sapması kabul edildi: müşteri hizmetleri açıkta %22, kapalıda %37,5; kapalıda Form %4,6, Log %1,8. Bölme senaryo grubuyla yapıldığı için ek üretim bunları düzeltmez
  - Plan ve bölme tohumunun SHA-256 özetleri `build`'den önce yayımlandı ([taahhüt](docs/gold-set/composition.md#commitments))
  - İlk `build` gerçek sağlayıcı alan adlı e-postalar yüzünden geri çekildi, özeti `ccbc3ab1…` geçersiz. Aynı tohumlarla yeniden üretildi; metinler aynı çıktı, yalnızca doldurulan değerler değişti
- Sahte e-posta adresleri yalnızca `example.com` alan adında üretilir ([karar 0016](docs/decisions/0016-sahte-eposta-example-com.md)): addan türeyen adres gerçek bir sağlayıcıda birine ait olabilir ve açık bölümde özel nitelikli veriyle yan yana yayımlanacaktı
- İlk yayın v0.0.1: [`mahrem`](https://pypi.org/project/mahrem/) PyPI'de, [`mahrem-core`](https://crates.io/crates/mahrem-core) crates.io'da, [GitHub Release](https://github.com/thebozturk/mahrem/releases/tag/v0.0.1)
  - Yayın akışı ([karar 0013](docs/decisions/0013-yayin-akisi.md)) TestPyPI provası ve gerçek yayınla uçtan uca denendi
  - Sonraki sürümler yalnızca etiketle çıkar; adımlar CONTRIBUTING'de
- Daha önce: tohumların gizliliği ([karar 0014](docs/decisions/0014-tohumlarin-gizliligi.md)), veri üretimi prompt'unun düzeltmeleri (v2–v5) ve ret gerekçelerinde yer tutucu adı, `yabanci-alfabe` denetimi, benchmark CLI (`mahrem-bench`), yapısal tanıyıcılar (`analyze`), veri üretimi hattı, sahte değer üreticileri, harness ve LLM istemcisi, altın set kompozisyonu, zor örnekler seti, yönerge 0.2.0, altın set şeması

## Sıradaki

1. Model kararı (Hazırlık'ın çıkış kapısı): hazır model, ince ayar ya da yeni model; [aday raporu](reports/candidates-gold-v0/README.md) dayanak
2. Etiketleme iş akışı: tanıyıcılar, NER ve sözlükler; uyuşmazlıkta yerel LLM; Argilla
3. Veri üretimi, v1'den önce: yer tutucunun hemen ardından harf ya da `.harf` gelen metin reddedilir (`gold-v0-001299`'da `…@example.com.com`)

## Yarım kalan iş

v0.1.0: etiket ve yayın onayı proje sahibinde ([sürüm çıkarma](CONTRIBUTING.md#sürüm-çıkarma)).

## Açık sorular

- Metin türü başına senaryo az olunca (müşteri hizmetlerinde 16) türlerin payı iki bölüme dengesiz dağılıyor. Bölüm başına 1.000 belgeye çıkarken senaryo sayısı artırılmalı mı?
- `mahrem-llm` yalnızca `http` konuşuyor. TLS ilk uzak uçla (gateway) gelecek; `reqwest`'in TLS kökleri CDLA-Permissive-2.0 lisanslı, izin listesinde değil.

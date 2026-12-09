# 0036: İnce ayarlı modelin yayını

Durum: kabul edildi
Tarih: 2026-12-09

## Bağlam

İnce ayarlı GLiNER2.5, altın set v0'ın kapalı bölümünde %90,9 sızıntısız belgeye ulaştı ([rapor](../../reports/finetune-gold-v0/README.md)). [0018](0018-model-karari-gliner2.5-ince-ayar.md) modeli seçti; ağırlıkların yayını ayrı bir karara kaldı. [0023](0023-egitim-verisinin-bilesimi.md) de bir soruyu bu karara bıraktı: yayınlanacak model, altın setin değer listeleriyle eğitim verisinin listeleri birleştirilerek mi eğitilecek?

Mahrem açık kaynaktır. Modeli ve onu üreten veriyi başkaları kullanabilmeli, yeniden üretebilmeli ve geliştirebilmeli.

## Karar

- **Yayınlanan model:** Ölçülen modelin kendisi, yani 2. tohumun 2000. adımı. Yeniden eğitilmez.
- **Yer:** Hugging Face'te `mahrem-ai/gliner2.5-mahrem-tr-v1`. Mahrem modeli Hugging Face'in commit SHA'sıyla sabitler.
- **İçerik:**
  - **PyTorch:** ağırlıklar (`model.safetensors`), ayar ve tokenizer dosyaları; gliner2'nin `from_pretrained`'ıyla açılır.
  - **ONNX (`onnx/`):** kodlayıcı ve sınır başlığı tek grafikte; ön işleme gliner2'de kalır. Yayınlanan dosya, 0025'teki doğrulamadan geçen dosyanın kendisidir. Açık bölüm ve zor örnekler için yapılan iki dışa aktarma yalnızca iki düğümün hata ayıklama üst verisinde ayrışır.
    - [0037](0037-ner-calisma-zamani-ve-model-edinme.md)'den sonra grafik çekimser kalma çıktısıyla (`null_logits`) yeniden aktarıldı, aynı kümelerde yeniden doğrulandı ve yeni bir commit'le yüklendi.
  - **`query-names.toml`:** etiketlerin sorgu adları ([0024](0024-gliner-sorgu-adlari.md)). Model bu adlarla eğitildi; başka adlarla ölçülmedi.
  - **Model kartı:** kullanım, sonuçlar ve sınırları, eğitim, yeniden üretme, lisans.
- **Lisans:** Apache-2.0.
  - Zincir: `fastino/gliner2.5-multi-v1` → `newmindai/gliner2.5-kvkk-tr-v2` → bu model; hepsi Apache-2.0.
  - Eğitim verisini Qwen3.5 9B (Apache-2.0) yazdı. Çıktısıyla eğitilen modele kısıt yok.
  - Kart, başlangıç modelinde neyin değiştiğini yazar.
- **Eğitim verisi:** `datasets/train-v1/` altında, CC BY 4.0 ([0006](0006-acik-veri-setleri.md)); CI altın set biçiminde doğrular. Senaryo, ağırlık ve değer dosyaları zaten [`docs/training/`](../training/README.md)'dedir.
- **Sürümleme:**
  - Her eğitim turu yeni bir sürümdür (`-v2` …) ve kendi kapalı ölçümünü sayar ([0025](0025-ince-ayar-secim-protokolu.md)).
  - Yayınlanmış bir sürümün ağırlıkları değişmez; kart düzeltmeleri yeni bir commit'tir.
- **0023'ün sorusu:** Yayınlanan model iki listeyle eğitilmez. Altın setin değerleriyle eğitilen bir modelin kapalı bölümdeki skoru ezberi ölçer; yayınlanan model de ölçülmemiş olur.
- **Katkı:**
  - Eğitim verisi, senaryolar, değer listeleri ve betikler repodadır. Yeni bir sürüm, pull request'le önerilen bir veri ya da ayar değişikliğiyle başlar.
  - Kapalı bölüm yayınlanmadığı için onu yalnızca proje sahibi ölçer.

## Reddedilenler

- **Yalnızca ONNX:** gliner2 ile kullanmak ve yeniden eğitmek PyTorch ağırlıklarını ister.
- **Yalnızca PyTorch:** Mahrem'in Rust tarafı ONNX kullanacak. Herkesin kendi dönüştürmesi, doğrulanmış dosyanın yerine doğrulanmamış bir dosya koyar.
- **Kişisel hesap:** Katkıcılar ve ileride birden çok bakımcı için organizasyon gerekir. 0006 açık veri setleri için `mahrem-ai`'yi zaten adlandırmıştı.
- **Eğitim verisini yalnızca Hugging Face'te tutmak:** 0006'daki gerekçe geçerli: veri, yönerge ve doğrulayıcı birlikte değişir.

## Sonuç

- **Repo:** eğitim verisiyle 6,2 MB büyür.
- **Sayıların kapsamı:** kartın sayıları Mahrem'in sentetik metninden gelir; gerçek trafikte ölçülmedi. Kart bunu açıkça yazar.
- **Dış katkıcılar:** yeni bir sürümün Kapı 2 sayısını kendileri üretemezler. Açık bölüm ve doğrulama kümesiyle çalışırlar; kapalı ölçümü proje sahibi yapar.
- **Mahrem'in içinde çalıştırmak:** modeli `mahrem-ner`'de çalıştırmak ayrı bir iştir.

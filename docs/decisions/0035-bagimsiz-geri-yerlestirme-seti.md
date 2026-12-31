# 0035: Bağımsız geri yerleştirme seti: gerçek LLM yanıtları, motoru görmeyen yazarlar, mühürlü tek ölçüm

Durum: kabul edildi; yazar sayısı, uyuşmazlıkta karar, örneklem ve çözülmeyen sayısı için yerini [0040](0040-bagimsiz-set-uc-yazar-ve-sayim.md) aldı
Tarih: 2026-12-08

## Bağlam

Kapı 2 geri yerleştirmede en az %99 istiyor. [Geri yerleştirme seti v0](../../datasets/restore-v0/README.md)'da sonuç 535/539 (%99,3), ama bu bir geliştirme sayısı:

- Set ile motoru aynı yazar (`claude-opus-5-5`) yazdı ve motor bu sete karşı geliştirildi.
- Setin beklenen çıktılarını anadili Türkçe biri henüz okumadı. Setin README'si okunduğunu yazıyordu; bu yanlıştı.
- Yanıtlar, bir LLM'in yazacağı düşünülerek yazılmış vakalar. Gerçek bir LLM'in maskeli metne ne yazdığı ölçülmedi. Sahte veri ölçümünde de sınır aynı ([0033](0033-sahte-veri-operatoru.md)).

## Karar

- **Kapı 2'nin geri yerleştirme sayısı ayrı bir sette, `restore-blind-v0`'da, bir kez ölçülür.** `restore-v0` geliştirme seti olarak kalır.
- **Girdi:** altın set v0'ın açık bölümünden metin türüne göre seçilen belgeler, span'leriyle. Seçimin tohumu köken kaydına yazılır.
- **Yanıtlar:**
  - Belge Mahrem'le maskelenir. Yerel bir LLM maskeli belgeyle bir iş yapar: müşteriye yanıt, meslektaşa özet, resmi yazı taslağı gibi.
  - Yanıt olduğu gibi alınır, düzeltilmez. Yer tutucu içermeyen yanıtlar sete girmez; sayıları raporda yazılır.
- **Beklenen çıktılar:**
  - Claude dışındaki iki model ailesi, birbirinden habersiz yazar. İkisi de beklenen metni ve çözülmeden kalacak yer tutucuların sayısını verir.
  - Yazarların gördüğü yalnızca üç şeydir: yanıt, yer tutucudan gerçek değere giden tablo ve [maskeleme kılavuzundaki](../masking.md) davranış kuralları. Motorun geri yerleştirme çıktısını görmezler.
  - İki çıktı birebir aynıysa kabul edilir, değilse kararı proje sahibi verir.
  - Proje sahibi uyuşan vakalardan rastgele %10'unu da okur. Bu örneklemde hatalı vakalar %2'yi geçerse hepsini okur ([0034](0034-altin-set-etiketlerinin-onayi.md)).
- **Boyut:** 300 vaka. Bir vakada birden çok yer tutucu olabilir ve vaka ancak hepsi doğruysa geçer.
- **Mühür ve tek ölçüm:**
  - Üretim boyunca motor yalnızca maskeler; geri yerleştirme hiçbir adımda çalışmaz.
  - Set ve SHA-256'sı, motor bu sette bir kez bile geri yerleştirme yapmadan commit'lenir.
  - İlk ölçüm mühürlü commit'te yapılır ve sonucu ne olursa yayımlanır. Kapı 2'nin sayısı bu ilk sayıdır.
  - Sonraki düzeltmeler raporda ayrı satırda verilir. İlk ölçümden sonra bu set de geliştirme setidir; bir sonraki bağımsız ölçüm yeni bir set ister.
- **Kim ne yapar:**
  - Motorun yazarı protokolü ve üretim aracını yazar. Vaka ve beklenen çıktı yazmaz.
  - Mühürden önce hiç kimse motoru setin içeriğine bakarak değiştirmez.
  - Üretim, modellerin durduğu makinede, yalnızca yerel uçla yapılır ([0009](0009-llm-yerel-uc.md)).

## Reddedilenler

- **Beklenen çıktıların hepsini proje sahibinin yazması:** En bağımsız yol bu, ama 300 vaka birkaç saat sürer. İki ailenin uyuştuğu vakalardaki hata oranını örneklem ölçer; eşik aşılırsa hepsi okunur.
- **`restore-v0` gibi kategori kategori yazılmış vakalar:** Daha hedefli, ama gerçek bir LLM'in ne yazdığını ölçmez. Kategorileri de motorun neyi bildiğini bilen biri seçerdi.
- **Beklenen çıktıyı motorun çıktısıyla karşılaştırıp yalnızca farkları okumak:** Daha hızlı, ama okuyan motorun cevabını görür ve ölçüm bağımsız olmaktan çıkar.

## Sonuç

- `restore-v0`'ın README'si düzeltildi: beklenen çıktılar henüz anadili Türkçe biri tarafından okunmadı. Kapı 2'nin bu sette değil bağımsız sette ölçüldüğü yazıyor.
- Üretim aracı (`mahrem-datagen restore`) ayrı bir PR'da gelir. Üretim, karar formu, mühür ve ölçüm ayrı adımlardır.
- **Sınırlar:**
  - Yanıtları tek bir yerel model yazar. Ticari modellerin yer tutucularla ne yaptığı ölçülmez; gerekirse ayrı bir set olur.
  - İki model ailesi aynı hatayı yapabilir. Bunu yalnızca örneklem yakalar.

## Uygulamada değişenler (2026-12-30)

Set kuruldu ve mühürlendi: [`datasets/restore-blind-v0/`](../../datasets/restore-blind-v0/README.md), 300 vaka. Karardaki "uyuşmazlıkta ve örneklemde karar proje sahibinin" maddesi uygulanmadı; bu bölüm o maddenin yerini alır.

- **Neden:** Formda 70 vaka vardı (44 uyuşmazlık, 26 örneklem) ve vakalar uzundu. Proje sahibi bir vaka okudu; gerisi için okuma gerektirmeyen kurallar yazıldı.
- **Kararı kim verdi:**

  | Yol | Örneklem | Uyuşmazlık |
  | --- | --- | --- |
  | Sayım | 0 | 28 |
  | Üçüncü model | 18 | 6 |
  | Çoğunluk | 7 | 7 |
  | Proje sahibi | 1 | 0 |
  | Motorun yazarı | 0 | 3 |

  - **Sayım:** İki yazarın metni aynı, çözülmeyen sayısı farklıysa bir betik yanıtta tabloda karşılığı olmayan yer tutucuları sayar ve sayısı tutan yazarı alır. Yanıtta başka biçimde yer tutucu sayılabilecek bir parça varsa çekimser kalır.
  - **Üçüncü model:** `mistralai/Mistral-Small-3.2-24B-Instruct-2506` (commit `95a6d26c`), iki yazarla aynı koşullarda beklenen çıktıyı yazar. Örneklemde üç çıktı birebir aynıysa ve sayım tutuyorsa vaka kabul edilir. Uyuşmazlıkta üçüncü modelin birebir tuttuğu yazar alınır; sayım da tutmalıdır.
  - **Çoğunluk:** Sayımın çekimser kaldığı vakalarda, metni ve sayısı üç yazardan en az bir başkasıyla aynı olan yazar alınır.
  - **Motorun yazarı:** Üç yazarın üç ayrı metin yazdığı 3 vakada (`0030`, `0099`, `0282`) kararı, proje sahibinin isteğiyle, motoru da yazan LLM (`claude-fable-5-2`) verdi. Motoru çalıştırmadı; [maskeleme kılavuzunun](../masking.md) kurallarına baktı. Bu, "motorun yazarı beklenen çıktı yazmaz" maddesinin istisnasıdır.
- **Sonuç:**
  - Örneklemin 26 vakasından 25'ini insan okumadı. "İki model ailesi aynı hatayı yapabilir; bunu yalnızca örneklem yakalar" sınırı artık daha zayıf karşılanıyor: yakalayan üçüncü bir model ailesidir.
  - Yazarlar çözülmeyen sayısını güvenilir yazmıyor: sayımın karar verdiği 28 vakanın hepsinde A'nın sayısı yanlıştı, üçüncü modelin sayısı 6'sında sayımdan farklıydı. Bir sonraki sette sayıyı yazar değil araç hesaplamalı.
  - Ölçüm raporu oranı motorun yazarının karar verdiği 3 vakayla ve onlarsız ayrı ayrı verir.
  - Sete anadili Türkçe biri bakmadı.

# 0031: Gizli bilgiler biçimle ya da önündeki bağlamla bulunur

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

ROADMAP'in v0.5 maddesi "API anahtarı ve benzeri sırlar: sağlayıcı önekleri ve rastgelelik" idi; [0027](0027-kaliba-dayali-taniyicilar.md) bu maddeyi bilerek dışarıda bırakmıştı. `SECRET` etiketi ([yönerge](../gold-set/labeling-guideline.md)) API anahtarı, erişim belirteci (JWT dahil), özel anahtar, parola, PIN, CVV ve tek kullanımlık kodu kapsar. Bu etiket hiç korunmuyordu: açık bölümde 31, zor örneklerde 6 span.

Açık bölümdeki 31 span'in yalnızca 5'i biçimiyle tanınabilir (`ghp_` ve JWT). Gerisi parola, PIN, CVV ya da kod; bunlar ancak yanlarındaki sözcükle ayırt edilir. Yalnızca önekli anahtarlar alınsaydı etiketin korunması düşük kalırdı. Kapsamı proje sahibi onayladı.

## Karar

- **Aynı tarayıcı yaklaşımı, yeni modül `secrets`:** Regex ya da yeni bağımlılık yok ([0027](0027-kaliba-dayali-taniyicilar.md)).
- **Bağlamsız, biçimle bulunanlar:**
  - **Sağlayıcı önekleri:** OpenAI ve Anthropic (`sk-`), GitHub (`ghp_`, `github_pat_` …), GitLab (`glpat-`), Slack (`xoxb-` …), AWS anahtar kimliği (`AKIA`, `ASIA`), Google (`AIza`), Stripe gizli anahtarı (`sk_live_`, `sk_test_` …), Hugging Face (`hf_`), npm (`npm_`) ve PyPI (`pypi-`).
    - Önek, gövdenin uzunluğu ve karakter kümesi denetlenir.
    - Gövdede en az bir rakam ya da büyük harf olmalı; `sk-` ile başlayan tireli bir sözcük anahtar sayılmaz.
    - Skor 0,95.
  - **JWT:** `eyJ` ile başlayan iki ya da üç parça. Başlık `"alg"` ya da `"typ"` içeren bir JSON nesnesine çözülmeli. Skor 0,95.
  - **Özel anahtar:** `-----BEGIN … PRIVATE KEY-----` satırından aynı adlı bitiş satırına kadar tek span; yönerge böyle istiyor. Skor 0,99.
- **Bağlamla bulunanlar:**
  - **`Bearer`:** ardından en az 16 karakterlik, rastgele görünen bir belirteç gelmeli. `Basic` yalnızca `Authorization`'dan sonra. Skor 0,9.
  - **Log ve yapılandırma alanları:** `password`, `token`, `secret`, `api_key` ve bunlarla biten adlar (`client_secret`, `access_token`). Değer `=` ya da `:`'dan sonra gelir. Skor 0,9.
  - **Bağlam sözcükleri:** *parola*, *şifre*, *password*, *PIN*, *CVV*, *anahtar*, *token*, *OTP* ve niteleyiciyle *kod*. Skor 0,85.
- **Değer bağlam sözcüğünden hemen sonra gelir:**
  - Araya ayraç (`:`, `=`), sözcüğün eki (`PIN'im`) ve dolgu sözcükleri ("olarak", "hatalı", "kullanılan") girebilir.
  - Değerin sonundaki ek atılır (`4821'dir`). Satır sonu yalnızca ayraçtan hemen sonra geçilir.
- **"Kod" tek başına bağlam değildir:**
  - Hemen önünde ya da son sekiz sözcükte bir niteleyici olmalı: *doğrulama*, *onay*, *SMS*, *tek kullanımlık*, *giriş*, *güvenlik*, *gizli*.
  - Hemen önünde *posta*, *hata*, *ürün*, *sipariş*, *kargo* gibi bir sözcük varsa kod gizli değildir.
- **Değerin biçimi türe göre:**
  - **CVV:** 3–4 rakam. **PIN:** 4–8 rakam.
  - **Parola, kod ve anahtar:** 3–8 rakam ya da en az bir harf ve bir rakam içeren değer.
  - **Yıl gibi okunan sayı alınmaz:** 1900–2099 arası dört haneli sayı ("şifremi 2024'te değiştirdim").
  - **Kabul edilmeyenler:** yer tutucu (`<GİZLİ_1>`), şablon değişkeni (`${DB_PASSWORD}`), maskelenmiş değer (`********`), URL ve e-posta.
- **Rastgelelik yalnızca bağlamla:**
  - Anahtar bağlamında (*token*, *anahtar*, `api_key=`) yalnızca harften oluşan bir değer de alınır. Bunun için en az 16 karakter, büyük ve küçük harf ve karakter başına en az 3,5 bit entropi gerekir. Skor 0,7.
  - 16 karakterden uzun ve entropisi 2,5 bitin altında kalan değer tekrarlıdır, alınmaz.
- **Politika değişmez:** `SECRET` bütün ön ayarlarda `maskele`.

## Reddedilenler

- **Bağlamsız rastgelelik:** Hash, UUID, commit SHA ve base64 veri de maskelenirdi. Bunlar log ve teknik metinlerde sık geçer ve gizli değildir.
- **Değerden sonra gelen bağlam** ("gunes*78 kodu", "435254 kodunu"): "AB1234 kodu" aynı sıklıkla bir sipariş ya da ürün kodudur; değerin kendisi ikisini ayırmaz. Açık bölümde 2 span bu yüzden kaçıyor.
- **Düz sözcük parolalar** ("şifrem kedi"): "şifremi unuttum"daki "unuttum" da parola sayılırdı.
- **Sağlayıcı sağlama toplamları** (GitHub belirtecinin CRC32'si): Gerçek belirteçlerde kesinliği artırırdı, ama sentetik değerlerin hiçbiri sağlamayı tutmuyor. Önek, uzunluk ve karakter kümesi bugün yanlış alarm vermiyor.
- **Stripe'ın `pk_` anahtarı:** Herkese açık anahtardır, gizli değildir.
- **`kvkk-katı`'da gizli bilgiyi engellemek:** Gizli bilgi KVKK m.6 kategorisi değildir. Maskelenen anahtar LLM'e ulaşmaz ve yanıtta geri gelir.

## Sonuç

- **İlk ölçüm** ([rapor](../../reports/gold-v0-secrets/README.md)):
  - açık bölümde `SECRET`'ın korunması %0'dan %83,9'a çıktı (26/31); fazla tahmin yok;
  - zor örneklerde 6/6;
  - bütün etiketlerde sızıntısız belge oranı %15,4'ten %16,2'ye çıktı.
- **Açık bölümde bulunan bir hata düzeltildi:** Bağlamla bulunan değerin uzunluk sınırı 128 karakterdi ve büyük harfle yazılmış uzun bir JWT'yi düşürüyordu; sınır 2.048 oldu. Sayılar bu yüzden bir geliştirme ölçümüdür.
- **Değerleri projenin kendi üreticisi yazdı:** iki önek, tek bir JWT başlığı ve tek bir parola kalıbı var. Başka sağlayıcıların anahtarları ve insanların yazdığı parolalar ölçülmedi. Kapalı bölümde henüz ölçülmedi.
- **Geri yerleştirme seti 535/539'da kaldı.** Yapısal kapsamın sonucu sayısı sayısına aynı.
- **Oturuma etkisi:** Oturum, bulunan gizli bilgiyi sonraki mesajlarda da arar ([0026](0026-oturum-bildigi-degerleri-arar.md)). 3 haneli bir CVV ya da kod sonraki mesajlarda her geçtiği yerde maskelenir.

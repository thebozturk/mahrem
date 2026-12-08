# Veri üretimi

`mahrem-datagen` Türkçe sentetik metin üretir.
- Yerel bir LLM metni yer tutucularla yazar (`{KİŞİ_1}`, `{TELEFON_1}`).
- Değerleri çekirdeğin üreticileri yerleştirir ([0010](decisions/0010-sahte-deger-ureticileri.md)).
- Değeri araç koyduğu için span'lerin yeri ve etiketi kesindir.

## Akış

1. **Plan:** Her örneğin metin türü, senaryosu, varlıkları, çocuk işaretleri ve zor durumu tohumdan belirlenir. Oranlar [kompozisyon hedeflerini](gold-set/composition-v0.json) tutturacak ağırlıktadır.
2. **Prompt:** [`prompts/system.txt`](../crates/mahrem-datagen/prompts/system.txt) ve [`prompts/scenarios.toml`](../crates/mahrem-datagen/prompts/scenarios.toml). Senaryo bölme grubudur. Yer tutucu kuralları ve örnekleri kullanıcı mesajındadır; `prompt.rs` onları planın kendi anahtarlarından kurar, prompt'ta plan dışı yer tutucu adı geçmez. Prompt'lar binary'ye gömülüdür; özetleri köken kaydına yazılır.
3. **Denetim:** Eksik, fazla ya da bozuk yer tutucu, yer tutucuya yapışık metin, yer tutucu dışında kalmış veri (numara, e-posta, listedeki adlar) ve Latin dışı harf (Çince, Kiril …) aranır. Bulunan örnek gerekçesiyle reddedilir.
   - **Yapışık metin:** Yer tutucunun hemen ardından harf ya da nokta ve harf geliyorsa (`{E_POSTA_1}.com`) metin değere yapışır ve değerin parçası sanılır: `…@example.com.com`. Gerekçe `yapisik-metin`. Ek kesme işaretiyle yazıldığı için (`{KİŞİ_1}'in`) denetime takılmaz.
4. **Doldurma:** Yer tutucuya eklenen eke uyan değer seçilir ("Ahmet'in", "Ayşe'nin"). Uyan değer yoksa örnek `ek-uyumsuz`, eke uyan değer metinde zaten geçiyorsa `deger-cakismasi` gerekçesiyle reddedilir.
5. **Zor durum:** Türkçe karaktersiz yazım, büyük ya da küçük harf, yazım hatası, boşluklu, satıra bölünmüş ya da yazıyla yazılmış numara, "at/nokta"lı e-posta. Belirsiz ad ve kişi adlı yer, doldurmada seçilir.
6. **Doğrulama:** Kayıt altın set doğrulayıcısından hiçbir bulgu olmadan geçmelidir.
7. **Birleştirme (`build`):** Tekilleştirme, grup düzeyinde bölme, açık ve kapalı dosya, iki bölüm için kompozisyon raporu ve kapalı bölüm özeti. Rapor tekrarları kaynağa göre yalnızca sayı olarak yazar; yalnızca girdinin kendi içindeki tekrarlar kimlikle listelenir.

## Gereksinimler

- **Yerel, OpenAI uyumlu bir `chat/completions` sunucusu:** örneğin `mlx_lm.server`, `llama.cpp` sunucusu ya da vLLM.
- **İstemci varsayılan olarak yalnızca yerel adreslere bağlanır** ([0009](decisions/0009-llm-yerel-uc.md)). Kurum içi bir sunucu için `allow_remote = true` gerekir; bu ayar köken kaydına yazılır.
- **Modelin lisansı:** Kullandığın modelin lisansı, çıktısıyla model eğitmene izin vermeli.

Derleme:

```sh
cargo build --release -p mahrem-datagen
```

## Plan

```toml
name = "deneme"            # örnek kimliklerinin öneki; çalıştırmalar arasında farklı olmalı
seed = "deneme-1"
items = 50
concurrency = 1            # sunucunun aynı anda işleyebildiği istek sayısı
max_attempts = 3           # geçici hatalarda (zaman aşımı, sunucu hatası)

[job]
endpoint = "http://127.0.0.1:8080/v1"
model = "<sunucunun bildiği model adı>"
model_revision = "<ağırlıkların sürümü, örneğin Hugging Face commit SHA'sı>"
temperature = 0.9
max_tokens = 700
# top_p = 0.95
# timeout_secs = 300
# allow_remote = false
```

```sh
mahrem-datagen run deneme.toml --out runs/deneme
```

- Kesilirse (Ctrl-C, çökme) aynı komut kaldığı yerden sürer.
- Aynı çıktı dizini başka bir planla ya da başka bir modelle sürdürülemez.
- Komut sonunda kabul ve ret sayıları yazılır. Ret gerekçeleri ana gerekçeye göre toplanır: önce ana gerekçe ve toplamı, altında en sık beş ayrıntı.
- Gerekçeye model metni yazılmaz, yalnızca plandaki anahtarlar ve kısa ayrıntı:
  - Bilinmeyen yer tutucunun adı yalnızca yer tutucu biçimindeyse (büyük harf, rakam, `_`; en çok 40 karakter) yazılır: `bilinmeyen-yer-tutucu TARİH_1`. Değilse `bilinmeyen-yer-tutucu ?`.
  - `ek-uyumsuz`'daki ek yalnızca küçük Türkçe harflerden oluşuyor ve en çok 10 karakterse yazılır; değilse `?`.
- İlerleme logları saniyedeki token sayısını gösterir.
- Köken kaydına (`run.json`) planın tohumu değil, yalnızca SHA-256 özeti (`seed_sha256`) yazılır.

## Eğitim verisi girdileri

Altın set gömülü senaryolarla, gömülü etiket ağırlıklarıyla ve çekirdeğin değer listeleriyle üretilir. Eğitim verisi altın setten ayrı olmalıdır ([0018](decisions/0018-model-karari-gliner2.5-ince-ayar.md)): kendi senaryoları ve altın setin listeleriyle örtüşmeyen değerleri olur. Bunlar `[job]` tablosunda dosya yolu olarak verilir; yollar plan dosyasına göre çözülür:

```toml
[job]
# … uç, model, sürüm
scenarios = "senaryolar.toml"   # prompts/scenarios.toml ile aynı biçim; her metin türü dolu
weights = "agirliklar.toml"     # Log dışındaki metin türlerinde etiket ağırlıkları
values = "degerler.toml"        # değer listeleri
```

```toml
# agirliklar.toml: verilmeyen etiket gömülü ağırlığını korur
[weights]
ORGANIZATION = 8
HEALTH = 6
```

```toml
# degerler.toml
[labels]                        # özel nitelikli etiketler ve ORGANIZATION; tam değerler
HEALTH = ["kansızlık", "gut"]
ORGANIZATION = ["Örnek Kooperatifi"]

[names]                         # üçü birlikte verilir
female = ["Nehir"]
male = ["Kuzey"]
surnames = ["Yamaç"]
```

- **Listesi verilen etikette çekirdeğin listesi hiç kullanılmaz.** Başka etiket için liste verilirse hata verir; sessizce yok sayılmaz.
- **Liste verilmeyenler:** adres ve yapısal numaralar çekirdeğin üreticileriyle kalır. Belirsiz ad zor durumu (`ambiguous_name`) de çekirdeğin listesinden gelir.
- **Kişi adlı yer zor durumu:** kurum listesi verildiyse kurumda uygulanmaz. Kişi adı taşıyan kurumlar listede yer almalıdır.
- **Köken kaydı:** dosyaların SHA-256 özeti `run.json`'a `inputs` olarak girer. Dosya verilmezse plan, değerler ve rastgele sayı akışı altın setteki gibidir.
- **Tekilleştirme:** eğitim verisi `build --against` ile altın setin iki bölümüne ve zor örneklere karşı tekilleştirilir; `--against` birden çok kez verilebilir. Rapor, atılanları kaynağa (her `--against` dosyası ve girdinin kendisi) ve türe (birebir, yakın) göre sayar. `--against` dosyalarındaki kimlikler rapora girmez.
- **Katmanlı bölme:** `build --stratify` her metin türünün gruplarını tohumla sıralar ve ilk `--open-share` kadarını (yuvarlanır) açık bölüme alır. Seçenek verilmezse her grup ayrı ayrı bölünür; altın setin bölmesi böyledir.
- **Projenin eğitim verisi:** [`docs/training/`](training/README.md).

## Tohumlar

Denemede tohum serbest bir metindir. Altın sette ise plan tohumu ve bölme tohumu, kapalı bölüm açılana kadar gizlidir: plan tohumunu bilen, açık kodla kapalı bölümü yeniden üretebilir ([kompozisyon](gold-set/composition.md#seeds), [0014](decisions/0014-tohumlarin-gizliligi.md)).

- **Üret:** `openssl rand -hex 32`. Kısa ya da tahmin edilebilir bir tohum, yayımlanan özetinden bulunur. `build` 32 karakterden kısa bölme tohumunu reddeder.
- **Sakla:** Plan dosyası ve bölme tohumu dosyası (`*.seed`) repoda değil, git'in yok saydığı bir dizinde durur (`data/`, `runs/`). Kapalı bölüm gibi şifreli diskte ve yedekli tutulur, hiçbir dış servise gönderilmez; yapay zekâ asistanlarına da okutulmaz. Tohum komut satırında verilmez: kabuk geçmişine ve süreç listesine düşer.
- **Taahhüt et:** İki tohumun özetini `build`'den önce bir commit'le yayımla. Özet tohumu ele vermez, ama tohumun sonuçlar görüldükten sonra seçilmediğini kanıtlar.
- **Aç:** Kapalı bölüm açılınca tohumlar yayımlanır; herkes `printf %s "$tohum" | shasum -a 256` ile özetle karşılaştırabilir.

## Elle yazılmış belgeler

Altın set kompozisyonu v1'den itibaren her bölümde elle yazılmış belgeler ister; v0'da yoktur ([0015](decisions/0015-v0-elle-yazilmis-belge-yok.md)). Metinler yer tutucuyla yazılır, satır başına bir JSON nesnesi olarak:

```json
{"id": "hw-001", "domain": "chat", "text": "Kızım {KİŞİ_1}'in {SAĞLIK_1}'ı var, {TELEFON_1}'dan ulaşabilirsiniz.", "child": ["KİŞİ_1"], "values": {"SAĞLIK_1": "astım"}}
```

- **Yer tutucu adları:** etiketlerin yer tutucu adları ve sıra numarası (`KİŞİ_1`, `E_POSTA_2`). Liste [gold-set/README.md](gold-set/README.md)'dedir.
- **`child`:** çocuğa ait kişi ve yaş yer tutucuları.
- **`values`:** sabit değerler. Özel nitelikli veride anlamı metin belirlediği için verilmesi önerilir.
- **`hard_cases` ve `group`:** isteğe bağlı.

```sh
mahrem-datagen fill elle.jsonl --seed 1 --out elle.filled.jsonl
```

## Kör okuma

Birkaç çalıştırmanın metinleri, hangi modelden geldiği gösterilmeden karıştırılır. Modelleri Türkçe doğallığına göre karşılaştırmak için:

```sh
mahrem-datagen blind --run runs/a --run runs/b --per-run 25 --out kor-okuma
```

`kor-okuma/metinler.md` okunur ve puanlanır. Hangi metnin hangi modelden geldiği `anahtar.json`'dadır.

## Setin kurulması

```sh
openssl rand -hex 32 > data/gold-v0.seed     # bir kez, sürüm başına
mahrem-datagen build --run runs/gold-v0 --handwritten elle.filled.jsonl \
  --against datasets/hard-cases/hard-cases.jsonl --seed-file data/gold-v0.seed --out gold-v0
```

Çıktılar:
- `gold-v0.open.jsonl` ve `gold-v0.closed.jsonl`;
- `gold-v0.report.md`: iki bölümün dağılımı, hedeften sapmalar, kapalı bölüm özeti ve tohumların özetleri. Tohumların kendisi rapora girmez.

Sapma varsa planın örnek sayısı artırılmaz, çünkü plan değişirse çalıştırma sürdürülemez. Bunun yerine başka adla ikinci bir plan çalıştırılır ve `build`'e iki `--run` verilir.

Kapalı bölüm hiçbir dış servise gönderilmez ve bulutla eşitlenen bir dizinde tutulmaz ([kompozisyon](gold-set/composition.md#closed-part)).

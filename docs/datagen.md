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

## Bağımsız geri yerleştirme seti

Kapı 2'nin geri yerleştirme sayısı bu sette bir kez ölçülür ([0035](decisions/0035-bagimsiz-geri-yerlestirme-seti.md), [0040](decisions/0040-bagimsiz-set-uc-yazar-ve-sayim.md)). Set dört adımda üretilir. İlk ikisi harness'la çalışır; kesilirse aynı komutla kaldığı yerden sürer. Motor yalnızca maskeler: hiçbir adım geri yerleştirme yapmaz ve bir test aracın kaynağını buna göre denetler.

Bu bölüm ikinci seti (`restore-blind-v1`) üreten aracı anlatır. İlk set (`restore-blind-v0`) iki yazarla ve elle doldurulan bir formla kuruldu; nasıl kurulduğu [setin sayfasındadır](../datasets/restore-blind-v0/README.md).

### 1. Yanıtlar

- **Seçim:** Altın setin açık bölümünden en az bir span'i olan belgeler, metin türüne göre orantılı bir sıraya dizilir: sıranın her başında her tür, açık bölümdeki payı kadar yer alır.
- **Önceki set (`prior`):** Önceki bir setin `uretim.json`'u verilirse o sette kullanılmamış belgeler sıranın başına gelir. Kullanılmış bir belgeye o setteki işinden başka bir iş verilir.
- **İş:** Seçim tohumu her belgeye [beş işten](../crates/mahrem-datagen/prompts/restore/tasks.toml) birini verir: müşteriye yanıt, meslektaşa özet, resmi yazı, e-posta taslağı ya da yapılacaklar listesi.
- **Maskeleme ve yanıt:** Belge, span'leriyle ve varsayılan politikayla maskelenir. Yerel LLM maskeli metinle işi yapar. İstemde maskeli metnin önünde şu not durur: "Metindeki <…> biçimindeki ifadeler gizlenmiş kişisel verilerdir; yanıtında gerektiğinde aynen kullan."
- **Parçalar (`part`, `parts`):** Yanıtlar birkaç modele bölünebilir. Her model kendi planıyla çalışır; `p`. parçanın `i`. örneği, sıranın `i × parts + p − 1`. belgesidir. Parçaların örnek sayısı, seçim tohumu, altın seti ve önceki seti aynı olmalıdır.

```toml
name = "restore-blind-v1-yanit-1"
seed = "restore-blind-v1-yanit-1"
items = 110                # üç parçada 330: yer tutucusuz yanıtlar sete girmez
concurrency = 1

[job]
endpoint = "http://127.0.0.1:8080/v1"
model = "<model adı>"
model_revision = "<Hugging Face commit SHA'sı>"
gold = "../datasets/gold-v0/gold-v0.open.jsonl"     # plan dosyasına göre
selection_seed = "restore-blind-v1"                  # köken kaydına düz yazılır
prior = "../datasets/restore-blind-v0/uretim.json"   # isteğe bağlı
part = 1                                             # isteğe bağlı; varsayılan 1/1
parts = 3
# temperature = 0.7
# max_tokens = 1200
```

```sh
mahrem-datagen restore replies yanit-1.toml --out runs/restore-blind-v1/yanitlar-1
```

- **Yanıt:** Düşünme bloğu dışında olduğu gibi alınır.
- **Ret gerekçeleri:** `yer-tutucu-yok`, `uzunluk-siniri` ve `bos-yanit`. Sayıları üretim raporuna girer.
- **Yer tutucuya benzeyen:** Bu ölçüt motorun tanıyıcısından geniş tutulur, böylece motorun tanımadığı biçimler de sete girer. Şunlardan biri yeter:
  - açılı ayraç içinde bir ad (`<kisi_1>`, `<PERSON_1>`);
  - köşeli ya da süslü ayraç içinde bir ad ve numara (`[PHONE NUMBER 1]`);
  - tablodaki bir yer tutucu adının büyük harfle ve numarayla yazılışı (`KİŞİ_1`, `KISI 1`).
- **Köken kaydı:** seçim tohumu düz yazılır, çünkü açık bölümden seçilen sırayı herkes yeniden kurabilmeli. Altın set dosyasının ve önceki setin raporunun SHA-256'sı, istemin özeti, model, sürüm ve parça da köken kaydına girer.

### 2. Beklenen metinler

Claude dışındaki üç model ailesi beklenen metni ayrı ayrı yazar. Her yazarın planı, yanıt parçalarının toplamı kadar örnek ister.

```toml
name = "restore-blind-v1-yazar-a"
seed = "restore-blind-v1-yazar-a"
items = 330                # yanıt parçalarının toplamı
concurrency = 1

[job]
endpoint = "http://127.0.0.1:8080/v1"
model = "<birinci ailenin modeli>"
model_revision = "<Hugging Face commit SHA'sı>"
# Yanıt dizinleri, plan dosyasına göre; parçaların hepsi.
replies = ["runs/restore-blind-v1/yanitlar-1", "runs/restore-blind-v1/yanitlar-2", "runs/restore-blind-v1/yanitlar-3"]
# temperature = 0.0
# max_tokens = 2000
# json_mode = false        # sunucu response_format'ı destekliyorsa true
```

```sh
mahrem-datagen restore expected yazar-a.toml --out runs/restore-blind-v1/yazar-a
```

- **Yazarın gördüğü:** Yanıt ve yer tutucu tablosu. Tablodaki değer, yer tutucunun belgede ilk göründüğü yazımdır. Kurallar [maskeleme kılavuzunun](masking.md) geri yerleştirme kurallarıdır, istemde Türkçe yazılır: [`prompts/restore/expected-system.txt`](../crates/mahrem-datagen/prompts/restore/expected-system.txt).
- **Çıktı:** `{"text": …}`. Yazar çözülmeyen yer tutucuları saymaz. İstemin işaretlerini (`YANIT BAŞI`, `YANIT SONU` satırları) metne kopyalamışsa bunlar atılır.
  - Okunamayan çıktı `gecersiz-json`, boş metin `bos-metin`, içinde istem işareti kalmış metin `isaret-kalintisi` gerekçesiyle reddedilir; o vakada yazar oy vermez.
  - Reddedilmiş bir yanıtın örneği `yanit-yok` diye reddedilir.
- **Ön koşul:** Yanıt çalıştırmalarından biri bitmemişse komut başlamaz.

### 3. Çoğunluk ve karar formu

```sh
mahrem-datagen restore merge \
  --replies runs/restore-blind-v1/yanitlar-1 --replies runs/restore-blind-v1/yanitlar-2 \
  --replies runs/restore-blind-v1/yanitlar-3 \
  --expected runs/restore-blind-v1/yazar-a --expected runs/restore-blind-v1/yazar-b \
  --expected runs/restore-blind-v1/yazar-c \
  --out data/restore-blind-v1-form
```

- **Vakalar:** Kabul edilen ilk 300 yanıt (`--size`), seçim sırasıyla. Kimlikleri `restore-blind-v1-0001` biçimindedir (`--name`).
- **Çoğunluk:** Üç metinden en az ikisi birebir aynıysa beklenen metin odur. İki yazar aynı modelse komut durur.
- **Forma girenler:** Aynı metni yazan iki yazarın çıkmadığı vakalar. Çıktısı olmayan yazar oy vermez; iki yazarın metni farklı, üçüncünün çıktısı yoksa vaka forma girer.
- **Çözülmeyen sayısı:** Yanıttan hesaplanır: etiket adı ve numarası olan, tabloda karşılığı bulunmayan her yer tutucu bir sayılır ([kılavuz](masking.md#placeholders-the-llm-changes)). `<İmza>` ve `[Tarih]` gibi numarasız parçalar sayılmaz. Sayaç motorun tanıyıcısını çağırmaz.
  - `<>`, `[]` ya da `{}` içinde bilinmeyen bir ad ve numara (`<ADIM_2>`, `[Ek 1]`) sayılmaz. Yazan bunu yer tutucu diye yazmış olabilir; bu vakaların kimliklerini `restore build` ekrana ve üretim raporuna yazar (`count.uncertain_cases`). Mühürden önce bakılır.
- **Okuma:** `karar.md`'de her vakanın yer tutucu tablosu, yanıtı ve yazarların metinlerinin ayrıştığı yer vardır; metinlerin tamamı `karar.jsonl`'dadır. Yazarlar A, B ve C diye geçer; hangisinin hangi model olduğu `birlestirme.json`'dadır.
- **Karar:** `karar.jsonl`'da satırın `decision` alanına `"a"`, `"b"`, `"c"` ya da `"kendi"` yazılır. `kendi` kararında doğru metin `text`'e yazılır. Satırın başka alanı değiştirilmez.

### 4. Set

```sh
mahrem-datagen restore build --form data/restore-blind-v1-form --out datasets/restore-blind-v1
```

- **Boş karar:** Boş karar varsa set kurulmaz. `--allow-undecided` verilirse kurulur: kararı boş vaka sete girmez, kimliği üretim raporuna yazılır ve ölçümde geçmemiş sayılır. Oran, setteki vakalarla kararsız vakaların toplamına bölünür.
- **Denetim:** Her vakanın belgesi yeniden maskelenir. Maske, yanıtın yazıldığı metinle aynı olmalıdır. Formdaki yazar metinleri değiştirilmişse set kurulmaz.
- **Çıktılar:**
  - `restore-blind-v1.jsonl`: [geri yerleştirme seti biçiminde](../datasets/restore-v0/README.md). Vakanın `category`'si iştir.
  - `uretim.json`: modeller ve sürümleri, istem özetleri, ret gerekçeleri, çoğunluk sayıları, her yazarın çoğunlukla kaç vakada aynı yazdığı, kararlar, kararsız vakalar, sayım, her vakanın kaynak belgesi ve yanıt parçası, setin SHA-256'sı.
- **Mühür:** Set ve SHA-256'sı mühürlenmeden motor bu sette çalıştırılmaz. Ölçüm (`mahrem-bench restore`) mühürlü commit'te bir kez yapılır.

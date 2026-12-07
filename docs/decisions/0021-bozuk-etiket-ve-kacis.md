# 0021: Bozulan ve çevrilen yer tutucular çözülür, uydurulanlar kalır; girdideki yer tutucular kaçışa girer

Durum: kabul edildi
Tarih: 2026-12-07

## Bağlam

LLM'ler yer tutucuyu her zaman yazıldığı gibi geri vermez:

- çevirir: `<PERSON_1>`;
- biçimini bozar: `[KİŞİ 1]`, `<kisi_1>`;
- oturumda olmayanını uydurur: `<KİŞİ_3>`.

FR-09 bunlar için tanımlı bir davranış ister. Bir sorun daha var: kullanıcı ya da bir belge girdiye `<KİŞİ_1>` yazarsa, LLM bunu yanıta taşıyabilir ve geri yerleştirme oraya başka birinin değerini koyabilir.

## Karar

- **Toleranslı ayrıştırıcı.** Şu biçimler yer tutucu sayılır:
  - Yedi parantez türünden biri içinde, harfin büyüklüğü ve ayraç (`_`, boşluk, `-`, hiç) fark etmeden.
  - Parantezsiz `AD_n` (harf büyüklüğü fark etmez) ve büyük harfle `AD n`.

  Ad, Türkçe harfler ASCII'ye indirilerek karşılaştırılır. Etiket kimliği (`PERSON`) ve birkaç İngilizce eş ad çevrilmiş ad olarak tanınır.
- **Parantezsiz biçim dar tutulur.** Numaradan sonra başka bir rakam grubu gelemez (`KART 4111 …`), numara 0 ile başlayamaz, en çok 6 hanedir.
- **Oturumda karşılığı olan çözülür.** Olmayan olduğu gibi kalır ve `unresolved` olarak sayılır. Hiçbir zaman en yakın değerle doldurulmaz. Her yer tutucunun biçimi (`canonical`, `translated`, `malformed`) raporlanır.
- **Kaçış.** Ayrıştırıcının yer tutucu saydığı girdi metni de maskelenir. Bu metin sıradaki numarayla ayrı bir kayıt olur ve geri yerleştirmede aynen yazılır, eki de değişmez. Kişisel veriyle çakışırsa kişisel veri önce gelir. Böylece girdideki hiçbir metin gerçek bir değere dönüşmez.

## Reddedilenler

- **Yalnızca kanonik biçimi tanımak:** Çevrilen ve bozulan yer tutucular yanıtta kalır; setteki 56 vaka bunu sınıyor.
- **Uydurulan yer tutucuyu tahminle doldurmak:** Yanlış kişinin verisini yanıta yazmak, çözülmemiş bir yer tutucudan kötüdür.
- **Girdideki yer tutucuyu bozarak kaçmak** (görünmez karakter, `\<`): LLM'in gördüğü metni değiştirir, modeller bu karakterleri silebilir. Geri yerleştirmede de metin aynı dönmez.
- **Küçük harfli ve boşluklu parantezsiz biçim (`kişi 1`):** Doğal metinde geçer ("kişi 1 saat bekledi").

## Sonuç

Girdide büyük harfle `KART 1` gibi bir ifade kaçışa girer; aynen geri döndüğü için zararsızdır. LLM'in kendi yazdığı parantezsiz `KİŞİ_1` çözülür. Akışta parçalara bölünen yer tutucular kapsam dışıdır; gateway ile gelecek.

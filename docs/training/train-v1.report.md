# train-v1

- Bölme tohumu özeti (SHA-256): `90d72d6909d555c78d71caa40351053f4b6cbfbab6368411cbeae2516215699f`, açık pay: 0.1, türe göre katmanlı
- Kapalı bölüm özeti (SHA-256): `e6558fe134a4f1d8d74b69253b229af3b7159ca60efe3bb94e193e782ee485c6`
- Çalıştırma `train-v1-5e70673e1dfc`: model `mlx-community/Qwen3.5-9B-8bit`, sürüm `16daa4818c54ce5f5436f929d52542eb65bbed9d`, plan tohumu özeti `b9ecc236acfa3d3ef10544c1fde7afafdc5f47657e148cde7458ec068facdf37`
- Tekrar diye atılan: 0

## açık bölüm: 626 belge

- Metin türleri: CustomerSupport 35%, Email 14%, Chat 19%, Form 6%, Document 9%, SocialMedia 8%, Log 8%, Other 2%
- Varlık sayısı: 0: 22%, 1: 15%, 2-3: 30%, 4-5: 18%, 6+: 14%
- Etiketler: TCKN 47, YKN 31, VKN 22, IBAN 35, CARD_NUMBER 53, PHONE 100, EMAIL 89, PASSPORT 16, DRIVER_LICENSE 16, SGK_NUMBER 13, MERSIS 28, ACCOUNT_ID 69, LICENSE_PLATE 13, SERIAL_NUMBER 34, IP_ADDRESS 40, MAC_ADDRESS 36, DATE 80, SECRET 55, PERSON 226, ADDRESS 55, ORGANIZATION 141, AGE 53, ETHNIC_ORIGIN 36, POLITICAL_OPINION 50, BELIEF 42, ATTIRE 58, MEMBERSHIP 58, HEALTH 44, SEX_LIFE 59, CRIMINAL_RECORD 87, BIOMETRIC 25, GENETIC 72
- Yüksek riskli belge: 360, çocuk span: 17, zor durumlu belge: 19%, elle yazılmış: 0%

Hedeften sapmalar:

- child span sayısı: 17 (beklenen en az 20)

## kapalı bölüm: 5478 belge

- Metin türleri: CustomerSupport 31%, Email 16%, Chat 19%, Form 7%, Document 10%, SocialMedia 9%, Log 6%, Other 2%
- Varlık sayısı: 0: 23%, 1: 14%, 2-3: 30%, 4-5: 18%, 6+: 15%
- Etiketler: TCKN 519, YKN 129, VKN 131, IBAN 406, CARD_NUMBER 370, PHONE 861, EMAIL 941, PASSPORT 142, DRIVER_LICENSE 133, SGK_NUMBER 188, MERSIS 153, ACCOUNT_ID 631, LICENSE_PLATE 136, SERIAL_NUMBER 242, IP_ADDRESS 481, MAC_ADDRESS 363, DATE 773, SECRET 279, PERSON 2006, ADDRESS 641, ORGANIZATION 1311, AGE 441, ETHNIC_ORIGIN 311, POLITICAL_OPINION 468, BELIEF 458, ATTIRE 514, MEMBERSHIP 464, HEALTH 427, SEX_LIFE 484, CRIMINAL_RECORD 642, BIOMETRIC 370, GENETIC 524
- Yüksek riskli belge: 3034, çocuk span: 143, zor durumlu belge: 19%, elle yazılmış: 0%

Hedeften sapmalar:

- 1 varlıklı belge oranı: 14.1% (beklenen 15.0%-25.0%)
- 6+ varlıklı belge oranı: 15.3% (beklenen 5.0%-15.0%)

## Tekrarlar

Değerler etiket adıyla değiştirilip karşılaştırılır. Birebir: değerler dışında aynı metin; yakın: benzerlik ≥ 0.7.

| Benzediği | Birebir | Yakın |
| --- | --- | --- |
| girdinin kendisi | 0 | 0 |
| `gold-v0.open.jsonl` | 0 | 0 |
| `gold-v0.closed.jsonl` | 0 | 0 |
| `hard-cases.jsonl` | 0 | 0 |

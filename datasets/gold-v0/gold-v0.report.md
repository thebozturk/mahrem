# gold-v0

- Bölme tohumu özeti (SHA-256): `63b7f11f87388c0077d00863a842610eca4fede66a4791633815b39757e119b7`, açık pay: 0.5
- Kapalı bölüm özeti (SHA-256): `32a844611ea6185b0a71168ad35e242effe33f641c2329e6e1b9daa3d3f95234`
- Çalıştırma `gold-v0-f380c4968a62`: model `mlx-community/gemma-4-e4b-it-8bit`, sürüm `4255b21bd9a9d3fc807ef7abd80373f5e3a52a73`, plan tohumu özeti `4b0597addc0ae09857d0a2b2266e8c0df5fc4dde6d778fdec6239da3adfd9791`
- Tekrar diye atılan: 0

## açık bölüm: 681 belge

- Metin türleri: CustomerSupport 22%, Email 19%, Chat 19%, Form 7%, Document 10%, SocialMedia 11%, Log 9%, Other 3%
- Varlık sayısı: 0: 18%, 1: 20%, 2-3: 28%, 4-5: 21%, 6+: 14%
- Etiketler: TCKN 68, YKN 25, VKN 21, IBAN 63, CARD_NUMBER 48, PHONE 144, EMAIL 133, PASSPORT 26, DRIVER_LICENSE 16, SGK_NUMBER 28, MERSIS 38, ACCOUNT_ID 131, LICENSE_PLATE 18, SERIAL_NUMBER 47, IP_ADDRESS 82, MAC_ADDRESS 39, DATE 72, SECRET 31, PERSON 339, ADDRESS 115, ORGANIZATION 88, AGE 82, ETHNIC_ORIGIN 30, POLITICAL_OPINION 37, BELIEF 34, ATTIRE 30, MEMBERSHIP 36, HEALTH 36, SEX_LIFE 34, CRIMINAL_RECORD 30, BIOMETRIC 41, GENETIC 34
- Yüksek riskli belge: 341, çocuk span: 49, zor durumlu belge: 20%, elle yazılmış: 0%

Hedeften sapmalar:

- CustomerSupport oranı: 22.2% (beklenen 25.0%-35.0%)

## kapalı bölüm: 603 belge

- Metin türleri: CustomerSupport 37%, Email 16%, Chat 17%, Form 5%, Document 9%, SocialMedia 11%, Log 2%, Other 2%
- Varlık sayısı: 0: 21%, 1: 16%, 2-3: 32%, 4-5: 20%, 6+: 11%
- Etiketler: TCKN 62, YKN 14, VKN 14, IBAN 51, CARD_NUMBER 38, PHONE 131, EMAIL 110, PASSPORT 17, DRIVER_LICENSE 15, SGK_NUMBER 16, MERSIS 19, ACCOUNT_ID 42, LICENSE_PLATE 17, SERIAL_NUMBER 26, IP_ADDRESS 31, MAC_ADDRESS 25, DATE 63, SECRET 21, PERSON 263, ADDRESS 104, ORGANIZATION 91, AGE 64, ETHNIC_ORIGIN 27, POLITICAL_OPINION 46, BELIEF 33, ATTIRE 36, MEMBERSHIP 43, HEALTH 34, SEX_LIFE 29, CRIMINAL_RECORD 34, BIOMETRIC 23, GENETIC 40
- Yüksek riskli belge: 314, çocuk span: 53, zor durumlu belge: 20%, elle yazılmış: 0%

Hedeften sapmalar:

- CustomerSupport oranı: 37.5% (beklenen 25.0%-35.0%)
- Form oranı: 4.6% (beklenen 5.0%-15.0%)
- Log oranı: 1.8% (beklenen 3.0%-10.0%)

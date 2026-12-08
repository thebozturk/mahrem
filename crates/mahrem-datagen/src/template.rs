//! LLM çıktısındaki yer tutucuların ayrıştırılması.

use unicode_normalization::UnicodeNormalization as _;

/// Ayrıştırılmış metin parçası.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Düz metin.
    Text(String),
    /// Yer tutucu: planlanmış anahtar (`KİŞİ_1`).
    Slot(String),
}

/// Karşılaştırma için anahtar: ASCII'ye indirgenmiş, büyük harf, boşluk yerine `_`.
pub(crate) fn fold(s: &str) -> String {
    s.trim()
        .chars()
        .map(|c| match c {
            'İ' | 'ı' | 'i' => 'I',
            'Ş' | 'ş' => 'S',
            'Ğ' | 'ğ' => 'G',
            'Ü' | 'ü' => 'U',
            'Ö' | 'ö' => 'O',
            'Ç' | 'ç' => 'C',
            ' ' | '-' => '_',
            c => c.to_ascii_uppercase(),
        })
        .collect()
}

/// Model çıktısından düşünme bloğunu atar (açılışsız `</think>` dahil),
/// satır sonlarını `\n` yapar, baştaki ve sondaki boşluğu kırpar. Metnin
/// başka hiçbir yerine dokunmaz.
#[must_use]
pub fn strip_thinking(raw: &str) -> String {
    let mut s = raw.to_owned();
    while let Some(start) = s.find("<think>") {
        match s[start..].find("</think>") {
            Some(end) => s.replace_range(start..start + end + "</think>".len(), ""),
            None => s.truncate(start),
        }
    }
    // Düşünme kapalıyken model kimi zaman açılışsız bir `</think>` yazıyor:
    // önce taslak, sonra metnin son hali. Son hal kalır.
    if let Some(end) = s.rfind("</think>") {
        s.drain(..end + "</think>".len());
    }
    s.replace("\r\n", "\n").trim().to_owned()
}

/// Model çıktısındaki sarmalayıcıları temizler: düşünme bloğu (açılışsız
/// `</think>` dahil), kod bloğu, metni saran tırnak. Metni NFC'ye getirir.
#[must_use]
pub fn clean(raw: &str) -> String {
    let s = strip_thinking(raw);
    let mut s = s.as_str();
    if let Some(inner) = s.strip_prefix("```") {
        let inner = inner.split_once('\n').map_or("", |(_, rest)| rest);
        s = inner.strip_suffix("```").unwrap_or(inner).trim();
    }
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') && s.matches('"').count() == 2 {
        s = s[1..s.len() - 1].trim();
    }
    s.nfc().collect()
}

/// Ret gerekçesine yazılacak yer tutucu adı. Ad modelin metnidir; yer tutucu
/// biçimine uymuyorsa (büyük harf, rakam, `_`; en çok 40 karakter) `?` yazılır.
/// Böylece model metni komut çıktısına düşmez.
fn reason_name(inner: &str) -> &str {
    let name = inner.trim();
    let shaped = !name.is_empty()
        && name.chars().count() <= 40
        && name
            .chars()
            .all(|c| matches!(c, 'A'..='Z' | 'Ç' | 'Ğ' | 'İ' | 'Ö' | 'Ş' | 'Ü' | '0'..='9' | '_'));
    if shaped { name } else { "?" }
}

/// Metni parçalara ayırır. Ret gerekçesi kısadır; bilinmeyen ya da eksik yer
/// tutucuda yalnızca yer tutucunun adı eklenir, metin değil.
///
/// # Errors
///
/// Bozuk süslü parantez, bilinmeyen ya da eksik yer tutucu. Bilinmeyen yer
/// tutucunun adı yer tutucu biçiminde değilse `bilinmeyen-yer-tutucu ?`.
pub fn parse(text: &str, keys: &[String]) -> Result<Vec<Piece>, String> {
    let folded: Vec<(String, &String)> = keys.iter().map(|k| (fold(k), k)).collect();
    let mut pieces = Vec::new();
    let mut seen = vec![false; keys.len()];
    let mut rest = text;
    while let Some(open) = rest.find(['{', '}']) {
        if rest[open..].starts_with('}') {
            return Err("bozuk-yer-tutucu".into());
        }
        let after = &rest[open + 1..];
        let close = after.find('}').ok_or("bozuk-yer-tutucu")?;
        let inner = &after[..close];
        if inner.contains('{') || inner.chars().count() > 40 {
            return Err("bozuk-yer-tutucu".into());
        }
        let f = fold(inner);
        let i = folded
            .iter()
            .position(|(k, _)| *k == f)
            .ok_or_else(|| format!("bilinmeyen-yer-tutucu {}", reason_name(inner)))?;
        seen[i] = true;
        if open > 0 {
            pieces.push(Piece::Text(rest[..open].to_owned()));
        }
        pieces.push(Piece::Slot(folded[i].1.clone()));
        rest = &after[close + 1..];
    }
    if !rest.is_empty() {
        pieces.push(Piece::Text(rest.to_owned()));
    }
    let missing: Vec<&str> = keys
        .iter()
        .zip(&seen)
        .filter(|(_, s)| !**s)
        .map(|(k, _)| k.as_str())
        .collect();
    if !missing.is_empty() {
        return Err(format!("eksik-yer-tutucu {}", missing.join(",")));
    }
    Ok(pieces)
}

/// Bir yer tutucudan hemen sonra gelen ek: kesme işaretinden sonraki harfler
/// ya da doğrudan bitişik harfler. Küçük harf.
#[must_use]
pub fn suffix_after(next: Option<&Piece>) -> String {
    let Some(Piece::Text(t)) = next else {
        return String::new();
    };
    let t = t.strip_prefix(['\'', '’']).unwrap_or(t);
    mahrem_core::to_lowercase_tr(
        &t.chars()
            .take_while(|c| c.is_alphabetic())
            .collect::<String>(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(ks: &[&str]) -> Vec<String> {
        ks.iter().map(|&k| k.to_owned()).collect()
    }

    #[test]
    fn parses_and_matches_loosely() {
        let k = keys(&["KİŞİ_1", "TELEFON_1"]);
        let p = parse("Ben {KISI_1}, numaram {telefon 1}'dir.", &k).unwrap();
        assert_eq!(
            p,
            vec![
                Piece::Text("Ben ".into()),
                Piece::Slot("KİŞİ_1".into()),
                Piece::Text(", numaram ".into()),
                Piece::Slot("TELEFON_1".into()),
                Piece::Text("'dir.".into()),
            ]
        );
        assert_eq!(suffix_after(p.get(4)), "dir");
        assert_eq!(suffix_after(Some(&Piece::Text("’IN evi".into()))), "ın");
        assert_eq!(suffix_after(Some(&Piece::Text(" geldi".into()))), "");
    }

    #[test]
    fn rejects_bad_templates() {
        let k = keys(&["KİŞİ_1", "TELEFON_1"]);
        let err = |t: &str| parse(t, &k).unwrap_err();
        assert_eq!(err("Merhaba"), "eksik-yer-tutucu KİŞİ_1,TELEFON_1");
        assert_eq!(err("{TELEFON_1}"), "eksik-yer-tutucu KİŞİ_1");
        assert_eq!(err("{KİŞİ_1} { TARİH_1 }"), "bilinmeyen-yer-tutucu TARİH_1");
        assert_eq!(err("{KİŞİ_1} { Ad }"), "bilinmeyen-yer-tutucu ?");
        assert_eq!(err("{KİŞİ_1} {}"), "bilinmeyen-yer-tutucu ?");
        assert_eq!(err("{KİŞİ_1} {AD SOYAD}"), "bilinmeyen-yer-tutucu ?");
        assert_eq!(err("{KİŞİ_1} {ПРИВЕТ}"), "bilinmeyen-yer-tutucu ?");
        assert_eq!(err("{KİŞİ_1"), "bozuk-yer-tutucu");
        assert_eq!(err("{KİŞİ_1} }"), "bozuk-yer-tutucu");
        assert!(parse("Kimse yok.", &[]).is_ok());
    }

    #[test]
    fn cleans_wrappers() {
        assert_eq!(clean("<think>plan</think>\n```\nMerhaba\n```"), "Merhaba");
        assert_eq!(clean("\"Merhaba {KİŞİ_1}\""), "Merhaba {KİŞİ_1}");
        assert_eq!(clean("a\r\nb"), "a\nb");
        assert_eq!(
            clean("Taslak {KİŞİ_1}.\n</think>\n\nSon {KİŞİ_1}."),
            "Son {KİŞİ_1}."
        );
    }
}

//! Ağ adresleri: IPv4, IPv6 ve MAC.
//!
//! Adreslerde boşluk olmaz. Metin boşluk ve noktalamayla parçalara ayrılır;
//! her parça bütünüyle bir adres olarak okunur. Parçanın sonundaki noktalama
//! (cümle sonu), IPv4'teki port (`:8080`) ve baştaki alan adı (`IP:`, `MAC:`)
//! span'e girmez. Kesme işaretiyle gelen ek (`192.168.1.20'den`) zaten ayrı
//! parçadır.

use super::context::{has_context, has_counter_context};
use super::{Candidate, Entity};
use crate::Label;

/// Parçaları ayıran karakterler (boşluk dışında). `/` CIDR ve URL için:
/// `10.0.0.0/24`, `http://10.0.0.1/yol`.
const SPLIT: &[char] = &[
    ',', ';', '(', ')', '[', ']', '{', '}', '<', '>', '"', '\'', '’', '‘', '`', '=', '|', '/', '\\',
];
/// Parçanın sonunda span'e girmeyen noktalama.
const TRAILING: &[char] = &['.', ',', ':', ';', '!', '?', '-'];

/// Metindeki ağ adresi adayları.
pub(crate) fn scan(chars: &[char]) -> Vec<Candidate> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_whitespace() || SPLIT.contains(&chars[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() && !SPLIT.contains(&chars[i]) {
            i += 1;
        }
        let mut end = i;
        while end > start && TRAILING.contains(&chars[end - 1]) {
            end -= 1;
        }
        if let Some(c) = address(chars, start, end) {
            out.push(c);
        } else if let Some(colon) = label_prefix(&chars[start..end]) {
            // "MAC:84:3F:…", "IP:10.0.0.1"
            out.extend(address(chars, start + colon + 1, end));
        }
    }
    out
}

/// Parçanın başında harflerden oluşan bir alan adı ve `:` varsa `:`'nin yeri.
fn label_prefix(part: &[char]) -> Option<usize> {
    let colon = part.iter().position(|&c| c == ':')?;
    (colon > 0 && part[..colon].iter().all(char::is_ascii_alphabetic)).then_some(colon)
}

/// `chars[start..end]` bütünüyle bir adres mi?
fn address(chars: &[char], start: usize, end: usize) -> Option<Candidate> {
    let part = &chars[start..end];
    let (label, len, score, source) = if let Some((len, small)) = ipv4(part) {
        let score = if has_context(chars, start, start + len, Label::IpAddress) {
            0.9
        } else if has_counter_context(chars, start, Label::IpAddress) {
            return None;
        } else if small {
            // "1.2.3.4" bölüm ya da sürüm numarası da olabilir.
            0.3
        } else {
            0.6
        };
        (Label::IpAddress, len, score, "ipv4")
    } else if ipv6(part) {
        (Label::IpAddress, part.len(), 0.9, "ipv6")
    } else {
        (Label::MacAddress, part.len(), mac(part)?, "mac")
    };
    Some(Candidate {
        entity: Entity {
            label,
            start,
            end: start + len,
            score,
            source,
        },
        priority: 5,
    })
}

/// IPv4: dört oktet, her biri 0–255, baştaki sıfır yok. Ardından yalnızca
/// port gelebilir. (adresin uzunluğu, bütün oktetler tek haneli mi).
fn ipv4(part: &[char]) -> Option<(usize, bool)> {
    let mut i = 0;
    let mut small = true;
    for octet in 0..4 {
        if octet > 0 {
            if part.get(i) != Some(&'.') {
                return None;
            }
            i += 1;
        }
        let from = i;
        while i < part.len() && part[i].is_ascii_digit() {
            i += 1;
        }
        let digits: String = part[from..i].iter().collect();
        if digits.is_empty() || digits.len() > 3 || digits.len() > 1 && digits.starts_with('0') {
            return None;
        }
        if digits.parse::<u16>().ok()? > 255 {
            return None;
        }
        small &= digits.len() == 1;
    }
    let rest = &part[i..];
    let with_port = rest.first() == Some(&':')
        && (2..=6).contains(&rest.len())
        && rest[1..].iter().all(char::is_ascii_digit);
    (rest.is_empty() || with_port).then_some((i, small))
}

/// IPv6: 1–4 haneli onaltılık gruplar. Ya sekiz grup ya da tek bir `::` ve
/// en az bir 3+ haneli grup; saat (`10:05:10`) ve `std::fmt` elenir.
fn ipv6(part: &[char]) -> bool {
    let s: String = part.iter().collect();
    let compressed = s.matches("::").count();
    if compressed > 1 || s.contains(":::") {
        return false;
    }
    let groups: Vec<&str> = s.split(':').filter(|g| !g.is_empty()).collect();
    let valid = groups
        .iter()
        .all(|g| (1..=4).contains(&g.len()) && g.chars().all(|c| c.is_ascii_hexdigit()));
    if !valid || s.starts_with(':') && !s.starts_with("::") {
        return false;
    }
    if s.ends_with(':') && !s.ends_with("::") {
        return false;
    }
    if compressed == 0 {
        groups.len() == 8
    } else {
        (1..=7).contains(&groups.len()) && groups.iter().any(|g| g.len() >= 3)
    }
}

/// MAC: altı iki haneli onaltılık grup, hep `:` ya da hep `-` ile; ya da
/// noktalı üç dört haneli grup (`0000.5e00.5301`). Skor.
fn mac(part: &[char]) -> Option<f32> {
    let s: String = part.iter().collect();
    let hex = |g: &str, n: usize| g.len() == n && g.chars().all(|c| c.is_ascii_hexdigit());
    let has_letter = s.chars().any(|c| c.is_ascii_alphabetic());
    for sep in [':', '-'] {
        let groups: Vec<&str> = s.split(sep).collect();
        if groups.len() == 6 && groups.iter().all(|g| hex(g, 2)) {
            // Yalnızca rakamlı ve tireli biçim bir numara da olabilir.
            return Some(if sep == '-' && !has_letter { 0.5 } else { 0.9 });
        }
    }
    let groups: Vec<&str> = s.split('.').collect();
    (groups.len() == 3 && groups.iter().all(|g| hex(g, 4)) && has_letter).then_some(0.9)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<(Label, String, f32)> {
        let chars: Vec<char> = text.chars().collect();
        scan(&chars)
            .into_iter()
            .map(|c| {
                let e = c.entity;
                (e.label, chars[e.start..e.end].iter().collect(), e.score)
            })
            .collect()
    }

    fn texts(text: &str) -> Vec<String> {
        found(text)
            .into_iter()
            .filter(|f| f.2 >= 0.5)
            .map(|f| f.1)
            .collect()
    }

    #[test]
    fn finds_ipv4() {
        assert_eq!(
            texts("IP: 163.128.140.196 -> 53.49.22.96, ip=198.51.100.23 token"),
            ["163.128.140.196", "53.49.22.96", "198.51.100.23"]
        );
        assert_eq!(
            texts("192.168.1.20'den, 10.0.0.1:8080 ve 10.0.0.0/24."),
            ["192.168.1.20", "10.0.0.1", "10.0.0.0"]
        );
        assert_eq!(texts("IP:7.208.255.231"), ["7.208.255.231"]);
        assert_eq!(texts("http://203.0.113.7/giris"), ["203.0.113.7"]);
    }

    #[test]
    fn rejects_ipv4_lookalikes() {
        for t in [
            "1.2.3.4.5 sürümü",
            "256.1.1.1",
            "01.02.2024",
            "12.03.2024 10.00",
            "192.168.001.020",
            "v1.2.3.4",
            "1.250.000",
            "0555.000.00.40",
            "Sürüm 10.100.200.150 yayında",
            "madde 12.4.10.3",
        ] {
            assert!(texts(t).is_empty(), "{t}");
        }
        // Tek haneli oktetler: bölüm numarası olabilir; bağlam yoksa eşiğin altında.
        assert!((found("Bkz. 1.2.3.4")[0].2 - 0.3).abs() < 1e-6);
        assert_eq!(texts("Sunucu IP 1.2.3.4"), ["1.2.3.4"]);
    }

    #[test]
    fn finds_ipv6() {
        assert_eq!(
            texts("[DEBUG] 2a02:f28:736f:c52f::a4fd bağlandı; fe80::1ff:fe23:4567:890a"),
            ["2a02:f28:736f:c52f::a4fd", "fe80::1ff:fe23:4567:890a"]
        );
        assert_eq!(
            texts("2001:0db8:0000:0000:0000:ff00:0042:8329."),
            ["2001:0db8:0000:0000:0000:ff00:0042:8329"]
        );
        for t in ["10:05:10", "12:30", "std::fmt", "a::b", "::1", "dead:beef"] {
            assert!(texts(t).is_empty(), "{t}");
        }
    }

    #[test]
    fn finds_mac() {
        assert_eq!(
            texts("MAC adresi 84:3F:54:E1:78:E6, 9d-09-8f-fe-b4-e7 ve 0000.5e00.5301."),
            ["84:3F:54:E1:78:E6", "9d-09-8f-fe-b4-e7", "0000.5e00.5301"]
        );
        assert_eq!(texts("MAC:00:00:5E:00:53:01"), ["00:00:5E:00:53:01"]);
        for t in [
            "84:3F:54:E1:78",
            "84:3F:54:E1:78:E6:00",
            "84:3F-54:E1:78:E6",
            "1234.5678.9012",
            "10:05:10:11:12:13x",
        ] {
            assert!(texts(t).is_empty(), "{t}");
        }
        assert!((found("12-34-56-78-90-12")[0].2 - 0.5).abs() < 1e-6);
    }
}

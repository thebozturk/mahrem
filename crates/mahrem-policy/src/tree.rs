//! YAML metninden konumlu bir ağaç.
//!
//! Ayrıştırıcının olay akışı (`yaml-rust2`) okunur ve her düğüm satır ve
//! sütunuyla saklanır. Skalerler yazıldığı gibi metin kalır: `08500000000`
//! sayıya çevrilip baştaki sıfırını kaybetmez. Politika dosyasında gerekmeyen
//! YAML özellikleri reddedilir: çapa ve takma ad (`&`, `*`), etiket (`!!str`)
//! ve birden çok belge. Böylece takma adla büyüyen belgeler ("YAML bombası")
//! de olmaz.

use yaml_rust2::parser::{Event, Parser};
use yaml_rust2::scanner::{Marker, TScalarStyle};

use crate::FileError;

/// İç içe yapının en çok derinliği. Şemanın derinliği 3'tür.
const MAX_DEPTH: usize = 8;

/// Konumlu bir YAML düğümü. Satır ve sütun 1'den başlar.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Node {
    pub(crate) kind: Kind,
    pub(crate) line: usize,
    pub(crate) column: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Kind {
    /// Skaler, yazıldığı gibi. `plain`: tırnaksız.
    Scalar {
        text: String,
        plain: bool,
    },
    Seq(Vec<Node>),
    Map(Vec<(Node, Node)>),
}

impl Node {
    /// Değeri yazılmamış ya da `null`/`~` yazılmış düğüm.
    pub(crate) fn is_null(&self) -> bool {
        matches!(&self.kind, Kind::Scalar { text, plain: true } if matches!(text.as_str(), "" | "~" | "null" | "Null" | "NULL"))
    }

    /// Hata konumu bu düğüm.
    pub(crate) fn error(&self, message: impl Into<String>) -> FileError {
        FileError::at(self.line, self.column, message)
    }
}

/// Metni ağaca çevirir. Boş belge `None` verir.
pub(crate) fn parse(text: &str) -> Result<Option<Node>, FileError> {
    let mut parser = Parser::new_from_str(text);
    let mut root = None;
    loop {
        let (event, mark) = next(&mut parser)?;
        match event {
            Event::StreamStart | Event::DocumentStart | Event::DocumentEnd | Event::Nothing => {}
            Event::StreamEnd => return Ok(root),
            _ if root.is_some() => {
                return Err(at(mark, "dosyada tek bir YAML belgesi olmalı"));
            }
            event => root = Some(node(&mut parser, event, mark, 0)?),
        }
    }
}

fn next(parser: &mut Parser<std::str::Chars<'_>>) -> Result<(Event, Marker), FileError> {
    parser
        .next_token()
        .map_err(|e| at(*e.marker(), format!("YAML sözdizimi hatası: {}", e.info())))
}

fn at(mark: Marker, message: impl Into<String>) -> FileError {
    FileError::at(mark.line(), mark.col() + 1, message)
}

fn node(
    parser: &mut Parser<std::str::Chars<'_>>,
    event: Event,
    mark: Marker,
    depth: usize,
) -> Result<Node, FileError> {
    if depth > MAX_DEPTH {
        return Err(at(mark, "iç içe yapı çok derin"));
    }
    let kind = match event {
        Event::Scalar(text, style, anchor, tag) => {
            plain_yaml(mark, anchor, tag.is_some())?;
            Kind::Scalar {
                text,
                plain: style == TScalarStyle::Plain,
            }
        }
        Event::SequenceStart(anchor, tag) => {
            plain_yaml(mark, anchor, tag.is_some())?;
            let mut items = Vec::new();
            loop {
                let (event, m) = next(parser)?;
                if event == Event::SequenceEnd {
                    break;
                }
                items.push(node(parser, event, m, depth + 1)?);
            }
            Kind::Seq(items)
        }
        Event::MappingStart(anchor, tag) => {
            plain_yaml(mark, anchor, tag.is_some())?;
            let mut entries = Vec::new();
            loop {
                let (event, m) = next(parser)?;
                if event == Event::MappingEnd {
                    break;
                }
                let key = node(parser, event, m, depth + 1)?;
                if !matches!(key.kind, Kind::Scalar { .. }) {
                    return Err(key.error("anahtar metin olmalı"));
                }
                let (event, m) = next(parser)?;
                let value = node(parser, event, m, depth + 1)?;
                entries.push((key, value));
            }
            Kind::Map(entries)
        }
        Event::Alias(_) => return Err(at(mark, "takma ad (*) desteklenmez")),
        _ => return Err(at(mark, "beklenmeyen YAML yapısı")),
    };
    // Blok eşlemenin başlangıç işareti ilk anahtardan sonrasını gösterir;
    // eşleme ve liste ilk öğelerinin konumunu alır.
    let first = match &kind {
        Kind::Map(entries) => entries.first().map(|(k, _)| (k.line, k.column)),
        Kind::Seq(items) => items.first().map(|n| (n.line, n.column)),
        Kind::Scalar { .. } => None,
    };
    let (line, column) = first.unwrap_or((mark.line(), mark.col() + 1));
    Ok(Node { kind, line, column })
}

/// Çapa ve etiket desteklenmez.
fn plain_yaml(mark: Marker, anchor: usize, tagged: bool) -> Result<(), FileError> {
    if anchor != 0 {
        return Err(at(mark, "çapa (&) desteklenmez"));
    }
    if tagged {
        return Err(at(mark, "YAML etiketi (!) desteklenmez"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scalar(n: &Node) -> &str {
        match &n.kind {
            Kind::Scalar { text, .. } => text,
            _ => panic!("skaler değil: {n:?}"),
        }
    }

    #[test]
    fn scalars_keep_their_text_and_position() {
        let root = parse("a: 08500000000\nb:\n  - \"0.5\"\n  - 0.5\n")
            .unwrap()
            .unwrap();
        let Kind::Map(entries) = &root.kind else {
            panic!()
        };
        assert_eq!(scalar(&entries[0].1), "08500000000");
        assert_eq!((entries[0].1.line, entries[0].1.column), (1, 4));
        let Kind::Seq(items) = &entries[1].1.kind else {
            panic!()
        };
        assert_eq!((items[1].line, items[1].column), (4, 5));
        assert!(matches!(&items[0].kind, Kind::Scalar { plain: false, .. }));
        assert!(entries.iter().all(|(k, _)| !k.is_null()));
    }

    #[test]
    fn unsupported_yaml_is_rejected() {
        for (text, line) in [
            ("a: &x 1\nb: *x\n", 1),
            ("a: !!str 1\n", 1),
            ("a: 1\n---\nb: 2\n", 3),
            ("a: [1, 2\n", 2),
            ("? [a]\n: 1\n", 1),
        ] {
            let err = parse(text).unwrap_err();
            assert_eq!(err.line, Some(line), "{text:?}: {err}");
        }
        let deep = format!("{}1{}", "[".repeat(20), "]".repeat(20));
        assert!(parse(&deep).is_err());
        assert_eq!(parse("").unwrap(), None);
        assert_eq!(parse("# yalnızca yorum\n").unwrap(), None);
    }
}

//! Metnin en çok 600 karakterlik parçalara bölünmesi, ölçümdeki gibi
//! (`tools/candidates/predict.py`'deki `chunks`).

/// Parçanın en çok uzunluğu, code point.
pub(crate) const CHUNK: usize = 600;

fn rfind(window: &[char], needle: &[char]) -> Option<usize> {
    window.windows(needle.len()).rposition(|w| w == needle)
}

/// Parçaların `[başlangıç, bitiş)` aralıkları.
///
/// Kesim, pencerenin son satır sonundan, `". "`'nin noktasından ya da son
/// boşluktan (hangisi daha sondaysa) sonradır; hiçbiri yoksa ya da yalnızca
/// pencerenin ilk karakteriyse tam 600'den kesilir.
pub(crate) fn chunks(text: &[char]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    while text.len() - start > CHUNK {
        let window = &text[start..start + CHUNK];
        let cut = [
            rfind(window, &['\n']),
            rfind(window, &['.', ' ']),
            rfind(window, &[' ']),
        ]
        .into_iter()
        .flatten()
        .max()
        .filter(|&c| c > 0)
        .map_or(CHUNK, |c| c + 1);
        out.push((start, start + cut));
        start += cut;
    }
    out.push((start, text.len()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_after_the_last_space_newline_or_sentence_end() {
        let text: Vec<char> = format!("{} b\nc", "a".repeat(599)).chars().collect();
        assert_eq!(chunks(&text), [(0, 600), (600, 603)]);
        let text: Vec<char> = "a".repeat(1300).chars().collect();
        assert_eq!(chunks(&text), [(0, 600), (600, 1200), (1200, 1300)]);
        let short: Vec<char> = "kısa".chars().collect();
        assert_eq!(chunks(&short), [(0, 4)]);
    }
}

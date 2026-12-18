use serde::Deserialize;

use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Book {
    default: String,
    sizes: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: String,
    name: String,
    scale: f64,
}

#[test]
fn the_five_sizes_match_the_shared_file_in_order_and_scale() -> Result<(), serde_json::Error> {
    let book: Book = serde_json::from_str(BUNDLED)?;
    assert_eq!(book.default, TextSize::default().word());
    let ids: Vec<&str> = book.sizes.iter().map(|entry| entry.id.as_str()).collect();
    let words: Vec<&str> = TextSize::ALL.iter().map(|size| size.word()).collect();
    assert_eq!(ids, words);
    for (entry, size) in book.sizes.iter().zip(TextSize::ALL) {
        assert!(
            (entry.scale - size.scale()).abs() < f64::EPSILON,
            "{} no arquivo tem {}, e o núcleo tem {}",
            entry.id,
            entry.scale,
            size.scale()
        );
        assert!(!entry.name.is_empty());
    }
    Ok(())
}

#[test]
fn the_sizes_grow_from_small_to_largest_and_the_default_is_one() {
    let scales: Vec<f64> = TextSize::ALL.iter().map(|size| size.scale()).collect();
    assert!(scales.windows(2).all(|pair| pair[0] < pair[1]));
    assert!((TextSize::default().scale() - 1.0).abs() < f64::EPSILON);
}

#[test]
fn every_word_reads_back_and_an_odd_one_is_none() {
    for size in TextSize::ALL {
        assert_eq!(TextSize::from_word(size.word()), Some(size));
    }
    for odd in ["Grande", "padrão", "", "x-large", "grande "] {
        assert_eq!(TextSize::from_word(odd), None);
    }
    assert_eq!(Motion::from_word("reduzido"), Some(Motion::Reduzido));
    assert_eq!(Motion::from_word("completo"), Some(Motion::Completo));
    assert_eq!(Motion::from_word("reduced"), None);
    assert!(Motion::Reduzido.reduced());
    assert!(!Motion::default().reduced());
}

#[test]
fn the_serialized_word_is_the_same_word_the_reader_takes() -> Result<(), serde_json::Error> {
    for size in TextSize::ALL {
        assert_eq!(
            serde_json::to_string(&size)?,
            format!("\"{}\"", size.word())
        );
    }
    assert_eq!(serde_json::to_string(&Motion::Reduzido)?, "\"reduzido\"");
    Ok(())
}

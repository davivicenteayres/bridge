use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::de::{DeserializeOwned, Error, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub(crate) struct Names<'a>(pub(crate) &'a mut BTreeSet<&'static str>);

impl<'de> serde::Deserializer<'de> for Names<'_> {
    type Error = serde::de::value::Error;

    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Self::Error> {
        Err(Error::custom("only an enum has names"))
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        names: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        self.0.extend(names);
        self.deserialize_any(visitor)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option
        unit unit_struct newtype_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}

pub(crate) fn words<'de, E: Deserialize<'de>>() -> Vec<&'static str> {
    let mut names = BTreeSet::new();
    assert!(E::deserialize(Names(&mut names)).is_err() && !names.is_empty());
    names.into_iter().collect()
}

pub(crate) fn place(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let of = env!("CARGO_PKG_NAME").trim_start_matches("bridge-");
    root.join("Tests/shared/kept").join(of).join(name)
}

pub(crate) fn kept(name: &str) -> BTreeMap<u32, Value> {
    kept_in(&place(name))
}

fn by_the_one_people_use(name: &str) -> BTreeMap<u32, Value> {
    let of = place(name);
    let root = of.ancestors().nth(2).unwrap();
    kept_in(&root.join("4f2ea1d4").join(of.strip_prefix(root).unwrap()))
}

fn kept_in(folder: &Path) -> BTreeMap<u32, Value> {
    let Ok(files) = fs::read_dir(folder) else {
        return BTreeMap::new();
    };
    let one = |file: fs::DirEntry| {
        let path = file.path();
        let number = path.file_stem()?.to_str()?.parse().ok()?;
        Some((number, serde_json::from_slice(&fs::read(path).ok()?).ok()?))
    };
    files.map(|file| one(file.unwrap()).unwrap()).collect()
}

pub(crate) fn freeze(name: &str, number: u32, now: &Value) {
    assert!(
        std::env::var_os("KB_FREEZE").is_some(),
        "{name}: what is kept changed. An older Bridge may not read it: raise its number if it has \
         one, run this test with KB_FREEZE=1, and never touch the files that are there. Now: {now}"
    );
    fs::create_dir_all(place(name)).unwrap();
    let text = serde_json::to_string_pretty(now).unwrap();
    fs::write(place(name).join(format!("{number}.json")), text + "\n").unwrap();
}

fn is_last(name: &str, now: &Value) -> u32 {
    let all = kept(name);
    let last = all.last_key_value().map_or(0, |(number, _)| *number);
    assert_eq!(all.len(), usize::try_from(last).unwrap(), "{name}: a gap");
    if all.get(&last) == Some(now) {
        return last;
    }
    freeze(name, last + 1, now);
    last + 1
}

pub(crate) fn still_reads<T: Serialize + DeserializeOwned>(name: &str, now: &T) -> u32 {
    let number = is_last(name, &serde_json::to_value(now).unwrap());
    for (number, old) in kept(name).into_iter().chain(by_the_one_people_use(name)) {
        let read = serde_json::from_value::<T>(old);
        assert!(
            read.is_ok(),
            "{name} {number} no longer reads: {:?}",
            read.err()
        );
    }
    number
}

pub(crate) fn still_says(name: &str, now: &[(&str, Vec<&'static str>)]) -> u32 {
    let now: BTreeMap<&str, BTreeSet<&str>> = now
        .iter()
        .map(|(of, words)| (*of, words.iter().copied().collect()))
        .collect();
    let number = is_last(name, &serde_json::to_value(&now).unwrap());
    for (number, old) in kept(name).into_iter().chain(by_the_one_people_use(name)) {
        for (of, words) in old.as_object().unwrap() {
            for word in words.as_array().unwrap() {
                let known = now.get(of.as_str());
                let is_known = known.is_some_and(|it| it.contains(word.as_str().unwrap()));
                assert!(is_known, "{name} {number}: {of} lost {word}");
            }
        }
    }
    number
}

use std::path::Path;

pub const MADE_FOR_IT: &str = "only-for-a-proof";

pub fn is_one(data: &Path) -> bool {
    !is_a_persons(data) && has_the_mark(data)
}

fn has_the_mark(data: &Path) -> bool {
    data.join("KiwiBridge").join(MADE_FOR_IT).is_file()
}

fn is_a_persons(data: &Path) -> bool {
    data.components().any(|part| {
        let part = part.as_os_str().to_string_lossy();
        part.eq_ignore_ascii_case("users")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roster::tests::Folder;

    #[test]
    fn only_a_folder_made_for_the_proof_serves() {
        let folder = Folder::new();
        let proof = folder.0.join("proof");
        let list = proof.join("KiwiBridge/computers");
        std::fs::create_dir_all(&list).unwrap();
        std::fs::write(list.join("computers.json"), "{}").unwrap();
        assert!(
            !has_the_mark(&proof),
            "it has a list the proof did not make"
        );
        assert!(!is_one(&proof));
        std::fs::write(proof.join("KiwiBridge").join(MADE_FOR_IT), "").unwrap();
        assert!(has_the_mark(&proof));
        assert_eq!(is_one(&proof), !is_a_persons(&folder.0));
    }

    #[test]
    fn a_persons_folder_never_serves_even_with_the_mark() {
        let folder = Folder::new();
        let person = folder.0.join("Users/dev/AppData/Roaming");
        std::fs::create_dir_all(person.join("KiwiBridge")).unwrap();
        std::fs::write(person.join("KiwiBridge").join(MADE_FOR_IT), "").unwrap();
        assert!(has_the_mark(&person));
        assert!(!is_one(&person));
        assert!(!is_a_persons(Path::new("/opt/kb-two/proof")));
        #[cfg(windows)]
        for (data, is_theirs) in [
            (r"C:\Users\dev\AppData\Roaming", true),
            (r"c:\users\dev", true),
            (r"C:\kb-two\proof", false),
        ] {
            assert_eq!(is_a_persons(Path::new(data)), is_theirs, "{data}");
        }
    }
}

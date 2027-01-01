use std::path::Path;

pub const MADE_FOR_IT: &str = "only-for-a-proof";

pub fn is_one(data: &Path) -> bool {
    let is_a_persons = data.components().any(|part| {
        let part = part.as_os_str().to_string_lossy();
        part.eq_ignore_ascii_case("users")
    });
    !is_a_persons && data.join("KiwiBridge").join(MADE_FOR_IT).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roster::tests::Folder;

    #[test]
    fn only_a_folder_made_for_the_proof_serves_and_never_a_persons() {
        let folder = Folder::new();
        let proof = folder.0.join("proof");
        let list = proof.join("KiwiBridge/computers");
        std::fs::create_dir_all(&list).unwrap();
        std::fs::write(list.join("computers.json"), "{}").unwrap();
        assert!(!is_one(&proof), "it has a list the proof did not make");
        std::fs::write(proof.join("KiwiBridge").join(MADE_FOR_IT), "").unwrap();
        assert!(is_one(&proof));

        let person = folder.0.join("Users/dev/AppData/Roaming");
        std::fs::create_dir_all(person.join("KiwiBridge")).unwrap();
        std::fs::write(person.join("KiwiBridge").join(MADE_FOR_IT), "").unwrap();
        assert!(!is_one(&person));
    }
}

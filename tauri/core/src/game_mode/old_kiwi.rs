use std::path::{Path, PathBuf};

use crate::computer::Computer;

fn kiwi_candidates(computer: Computer, home: Option<&Path>) -> Vec<PathBuf> {
    match computer {
        Computer::Mac => home
            .map(|home| home.join(".kiwi/bin/kiwi"))
            .into_iter()
            .chain([
                PathBuf::from("/opt/homebrew/bin/kiwi"),
                PathBuf::from("/usr/local/bin/kiwi"),
            ])
            .collect(),
        Computer::Windows => home
            .map(|home| home.join(".kiwi").join("bin").join("kiwi.exe"))
            .into_iter()
            .collect(),
    }
}

pub fn find_kiwi(computer: Computer) -> Option<String> {
    let home = crate::claude::home_folder(computer).map(PathBuf::from);
    kiwi_candidates(computer, home.as_deref())
        .into_iter()
        .find(|path| path.is_file())
        .map(|path| path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kiwi_is_looked_for_where_it_installs() {
        let home = Path::new("/Users/dev");
        assert_eq!(
            kiwi_candidates(Computer::Mac, Some(home)),
            [
                PathBuf::from("/Users/dev/.kiwi/bin/kiwi"),
                PathBuf::from("/opt/homebrew/bin/kiwi"),
                PathBuf::from("/usr/local/bin/kiwi"),
            ]
        );
        assert_eq!(
            kiwi_candidates(Computer::Windows, Some(Path::new("C:\\Users\\dev"))),
            [Path::new("C:\\Users\\dev")
                .join(".kiwi")
                .join("bin")
                .join("kiwi.exe")]
        );
        assert!(kiwi_candidates(Computer::Windows, None).is_empty());
    }
}

use std::env::split_paths;
use std::ffi::OsStr;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use bridge_core::{Computer, find_claude};

use crate::crossing::bundle::new_file;

const NAME: &str = "claude";
const NEXT: &str = "claude.next";
const LONGEST: u64 = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Search {
    Found(PathBuf),
    OthersMayChange(PathBuf),
    Nowhere,
}

fn us() -> u32 {
    rustix::process::geteuid().as_raw()
}

fn is_program(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|it| it.is_file() && it.mode() & 0o111 != 0)
}

fn only_we_change(path: &Path) -> bool {
    let is_kept = |path: &Path| {
        fs::metadata(path)
            .is_ok_and(|it| it.mode() & 0o022 == 0 && (it.uid() == us() || it.uid() == 0))
    };
    is_kept(path) && path.parent().is_some_and(is_kept)
}

fn is_plain(path: &Path) -> bool {
    let text = path.to_str();
    path.is_absolute() && text.is_some_and(|it| !it.contains([':', '\n', '\0']))
}

pub fn look_in(paths: Option<&OsStr>) -> Search {
    let folders = paths.map(|paths| split_paths(paths).collect::<Vec<_>>());
    let places = folders.unwrap_or_default().into_iter();
    let places = places.map(|folder| folder.join(NAME));
    let programs = places.filter(|it| is_plain(it) && is_program(it));
    let programs: Vec<PathBuf> = programs.collect();
    match programs.iter().find(|it| only_we_change(it)) {
        Some(found) => Search::Found(found.clone()),
        None => programs
            .into_iter()
            .next()
            .map_or(Search::Nowhere, Search::OthersMayChange),
    }
}

pub fn find_and_keep(
    home: Option<&str>,
    paths: Option<&OsStr>,
    folder: &Path,
) -> io::Result<Search> {
    if let Some(found) = find_claude(Computer::Mac, home) {
        return Ok(Search::Found(found.into()));
    }
    let search = look_in(paths);
    if let Search::Found(found) = &search {
        keep(folder, found)?;
    }
    Ok(search)
}

fn keep(folder: &Path, claude: &Path) -> io::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    let next = folder.join(NEXT);
    match fs::remove_file(&next) {
        Err(why) if why.kind() != io::ErrorKind::NotFound => return Err(why),
        _ => {}
    }
    let mut file = new_file(&next)?;
    file.write_all(claude.as_os_str().as_encoded_bytes())?;
    file.sync_all()?;
    fs::rename(&next, folder.join(NAME))
}

pub fn kept(folder: &Path) -> Option<PathBuf> {
    let no_link = rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK;
    let mut options = OpenOptions::new();
    let options = options
        .read(true)
        .custom_flags(no_link.bits().cast_signed());
    let file: File = options.open(folder.join(NAME)).ok()?;
    let facts = file.metadata().ok()?;
    if !facts.is_file() || facts.uid() != us() || facts.mode() & 0o077 != 0 {
        return None;
    }
    let mut text = String::new();
    file.take(LONGEST).read_to_string(&mut text).ok()?;
    let path = PathBuf::from(text);
    (is_plain(&path) && is_program(&path) && only_we_change(&path)).then_some(path)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::process::Command;
    use std::time::Duration;

    use bridge_core::ClaudeHost;

    use super::*;
    use crate::roster::tests::Folder;

    fn program(path: &Path, text: &str, mode: u32) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn a_claude_that_needs_the_node_beside_it_runs_from_the_kept_path() {
        let folder = Folder::new();
        let bin = folder.0.join("node v24").join("bin");
        program(&bin.join("claude"), "#!/usr/bin/env kb-node\n", 0o755);
        let node = "#!/bin/sh\nshift\necho \"node ran: $*\"\n";
        program(&bin.join("kb-node"), node, 0o755);
        let kept_in = folder.0.join("computers");
        let found = find_and_keep(None, Some(bin.as_os_str()), &kept_in).unwrap();
        assert_eq!(found, Search::Found(bin.join("claude")));
        let from = kept_in.clone();
        let host = ClaudeHost::new(Computer::Mac, None).or_from(move || kept(&from));
        let words = ["agents".to_owned(), "two words; $HOME".to_owned()];
        let request = host.request(&words, None, Duration::from_secs(5)).unwrap();
        let ran = Command::new(&request.executable)
            .args(&request.arguments)
            .env("HOME", &folder.0)
            .env("PATH", "/usr/bin:/bin")
            .output()
            .unwrap();
        let said = String::from_utf8(ran.stdout).unwrap();
        assert!(
            said.ends_with("node ran: agents two words; $HOME\n"),
            "{said}"
        );
    }

    #[test]
    fn it_takes_the_first_that_nobody_else_can_change() {
        let folder = Folder::new();
        let [open, shared, good] = ["open", "shared", "good"].map(|it| folder.0.join(it));
        program(&open.join("claude"), "", 0o777);
        program(&shared.join("claude"), "", 0o755);
        fs::set_permissions(&shared, fs::Permissions::from_mode(0o777)).unwrap();
        program(&good.join("claude"), "", 0o755);
        let paths = |all: &[&Path]| std::env::join_paths(all).unwrap();
        let all = paths(&[Path::new("relative"), &open, &shared, &good]);
        assert_eq!(look_in(Some(&all)), Search::Found(good.join("claude")));
        let bad = paths(&[&open, &shared]);
        assert_eq!(
            look_in(Some(&bad)),
            Search::OthersMayChange(open.join("claude"))
        );
        program(&good.join("claude"), "", 0o644);
        assert_eq!(look_in(Some(good.as_os_str())), Search::Nowhere);
        assert_eq!(look_in(None), Search::Nowhere);
        let kept_in = folder.0.join("computers");
        find_and_keep(None, Some(&bad), &kept_in).unwrap();
        assert!(!kept_in.exists());
    }

    #[test]
    fn a_kept_path_is_used_only_if_it_is_ours_and_still_good() {
        let folder = Folder::new();
        let claude = folder.0.join("bin").join("claude");
        program(&claude, "", 0o755);
        let kept_in = folder.0.join("computers");
        keep(&kept_in, &claude).unwrap();
        keep(&kept_in, &claude).unwrap();
        let file = kept_in.join(NAME);
        assert_eq!(fs::metadata(&file).unwrap().mode() & 0o777, 0o600);
        assert_eq!(kept(&kept_in), Some(claude.clone()));
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(kept(&kept_in), None, "others read it");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        fs::set_permissions(&claude, fs::Permissions::from_mode(0o775)).unwrap();
        assert_eq!(kept(&kept_in), None, "others change the program");
        fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
        fs::rename(&file, kept_in.join("real")).unwrap();
        symlink(kept_in.join("real"), &file).unwrap();
        assert_eq!(kept(&kept_in), None, "it is a link");
        fs::remove_file(&file).unwrap();
        for text in ["bin/claude", "", "/nowhere/claude"] {
            keep(&kept_in, Path::new(text)).unwrap();
            assert_eq!(kept(&kept_in), None, "{text}");
        }
    }
}

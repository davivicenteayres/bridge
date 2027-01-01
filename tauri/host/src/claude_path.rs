use std::env::split_paths;
use std::ffi::OsStr;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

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

fn only_we_change(path: &Path, is_private: &dyn Fn(u32) -> bool) -> bool {
    let is_kept = |path: &Path| {
        fs::metadata(path).is_ok_and(|it| {
            let is_open = it.mode() & 0o002 != 0;
            let is_shared = it.mode() & 0o020 != 0 && !is_private(it.gid());
            !is_open && !is_shared && (it.uid() == us() || it.uid() == 0)
        })
    };
    let keeps_folder = |path: &Path| path.parent().is_some_and(is_kept);
    let real = fs::canonicalize(path);
    is_kept(path) && keeps_folder(path) && real.is_ok_and(|it| keeps_folder(&it))
}

fn is_only_ours(group: u32) -> bool {
    let asks = |words: &[&str]| {
        let told = Command::new("/usr/bin/getent").args(words).output().ok()?;
        let text = String::from_utf8(told.stdout).ok()?;
        told.status.success().then_some(text)
    };
    let known = asks(&["group", &group.to_string()]).zip(asks(&["passwd"]));
    let me = asks(&["passwd", &us().to_string()]);
    known
        .zip(me)
        .is_some_and(|((of_group, all), me)| is_private_to(&me, &of_group, &all, group))
}

fn is_private_to(me: &str, of_group: &str, all: &str, group: u32) -> bool {
    let fields =
        |line: &str| -> Vec<String> { line.trim().split(':').map(str::to_owned).collect() };
    let (me, of_group, group) = (fields(me), fields(of_group), group.to_string());
    let ([name, _, _, first, ..], [called, _, number, members]) =
        (me.as_slice(), of_group.as_slice())
    else {
        return false;
    };
    let mut others = all.lines().map(fields);
    let is_shared = others.any(|it| it.first() != Some(name) && it.get(3) == Some(&group));
    let mut members = members.split(',').filter(|it| !it.is_empty());
    !name.is_empty()
        && name == called
        && *first == group
        && *number == group
        && members.all(|it| it == name)
        && !is_shared
}

fn is_plain(path: &Path) -> bool {
    let text = path.to_str();
    path.is_absolute() && text.is_some_and(|it| !it.contains([':', '\n', '\0']))
}

fn look_in(paths: Option<&OsStr>, is_private: &dyn Fn(u32) -> bool) -> Search {
    let folders = paths.map(|paths| split_paths(paths).collect::<Vec<_>>());
    let places = folders.unwrap_or_default().into_iter();
    let places = places.map(|folder| folder.join(NAME));
    let programs = places.filter(|it| is_plain(it) && is_program(it));
    let programs: Vec<PathBuf> = programs.collect();
    match programs.iter().find(|it| only_we_change(it, is_private)) {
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
    let search = look_in(paths, &is_only_ours);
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
    kept_if(folder, &is_only_ours)
}

fn kept_if(folder: &Path, is_private: &dyn Fn(u32) -> bool) -> Option<PathBuf> {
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
    (is_plain(&path) && is_program(&path) && only_we_change(&path, is_private)).then_some(path)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::time::Duration;

    use bridge_core::ClaudeHost;

    use super::*;
    use crate::roster::tests::Folder;

    fn only_ours(folder: &Path) {
        fs::create_dir_all(folder).unwrap();
        fs::set_permissions(folder, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn program(path: &Path, text: &str, mode: u32) {
        only_ours(path.parent().unwrap());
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
        assert_eq!(
            look_in(Some(&all), &|_| false),
            Search::Found(good.join("claude"))
        );
        let bad = paths(&[&open, &shared]);
        assert_eq!(
            look_in(Some(&bad), &|_| false),
            Search::OthersMayChange(open.join("claude"))
        );
        program(&good.join("claude"), "", 0o644);
        assert_eq!(look_in(Some(good.as_os_str()), &|_| false), Search::Nowhere);
        assert_eq!(look_in(None, &|_| false), Search::Nowhere);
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
        assert_eq!(kept_if(&kept_in, &|_| false), Some(claude.clone()));
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(kept_if(&kept_in, &|_| false), None, "others read it");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        fs::set_permissions(&claude, fs::Permissions::from_mode(0o775)).unwrap();
        assert_eq!(
            kept_if(&kept_in, &|_| false),
            None,
            "others change the program"
        );
        fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
        fs::rename(&file, kept_in.join("real")).unwrap();
        symlink(kept_in.join("real"), &file).unwrap();
        assert_eq!(kept_if(&kept_in, &|_| false), None, "it is a link");
        fs::remove_file(&file).unwrap();
        for text in ["bin/claude", "", "/nowhere/claude"] {
            keep(&kept_in, Path::new(text)).unwrap();
            assert_eq!(kept_if(&kept_in, &|_| false), None, "{text}");
        }
    }

    #[test]
    fn a_group_with_nobody_else_may_change_it_and_everyone_never() {
        let folder = Folder::new();
        let claude = folder.0.join("bin").join("claude");
        program(&claude, "", 0o775);
        fs::set_permissions(claude.parent().unwrap(), fs::Permissions::from_mode(0o775)).unwrap();
        let group = fs::metadata(&claude).unwrap().gid();
        let paths = Some(claude.parent().unwrap().as_os_str());
        let kept_in = folder.0.join("computers");
        keep(&kept_in, &claude).unwrap();
        let ours = |it| it == group;
        assert_eq!(look_in(paths, &ours), Search::Found(claude.clone()));
        assert_eq!(kept_if(&kept_in, &ours), Some(claude.clone()));
        assert_eq!(kept_if(&kept_in, &|_| false), None);
        fs::set_permissions(&claude, fs::Permissions::from_mode(0o777)).unwrap();
        assert_eq!(kept_if(&kept_in, &|_| true), None);
    }

    #[test]
    fn a_group_is_private_only_with_our_name_and_nobody_else() {
        let me = "dev:x:1000:1000::/home/dev:/bin/bash\n";
        let all = "root:x:0:0::/root:/bin/sh\ndev:x:1000:1000::/home/dev:/bin/bash\n";
        let another = format!("{all}guest:x:1001:1000::/home/guest:/bin/sh\n");
        for (me, of_group, all, group, wanted) in [
            (me, "dev:x:1000:\n", all, 1000, true),
            (me, "dev:x:1000:dev\n", all, 1000, true),
            (me, "dev:x:1000:dev,guest\n", all, 1000, false),
            (me, "dev:x:1000:\n", another.as_str(), 1000, false),
            (me, "users:x:1000:\n", all, 1000, false),
            (me, "dev:x:1001:\n", all, 1001, false),
            (me, "dev:x:1000:\n", all, 1001, false),
            (me, "dev:x:1001:\n", all, 1000, false),
            ("", "", "", 1000, false),
        ] {
            assert_eq!(
                is_private_to(me, of_group, all, group),
                wanted,
                "{of_group}"
            );
        }
    }

    #[test]
    fn the_folder_a_link_leads_to_must_also_be_ours_alone() {
        let folder = Folder::new();
        let (bin, real) = (folder.0.join("bin"), folder.0.join("lib").join("cli.js"));
        program(&real, "", 0o755);
        only_ours(&bin);
        symlink(&real, bin.join("claude")).unwrap();
        let look = || look_in(Some(bin.as_os_str()), &|_| false);
        assert_eq!(look(), Search::Found(bin.join("claude")));
        fs::set_permissions(real.parent().unwrap(), fs::Permissions::from_mode(0o777)).unwrap();
        assert_eq!(look(), Search::OthersMayChange(bin.join("claude")));
    }
}

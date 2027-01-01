use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::{fmt, fs};

use iroh::SecretKey;

use crate::about_you::is_in_an_account;
use crate::confirm::{ConfirmKey, Role};
use crate::crossing::bundle::{new_file, new_folder};
use crate::crossing::ledger::sync_folder;
use crate::join::{Accepting, Asks};
use crate::joining::{JoinKeys, delete_left_keys};
use crate::link::Link;
use crate::peers::{MachineId, OrderKey};
use crate::roster::{CouldNotAsk, Keys, Roster, RosterError, has_a_list};
use crate::starting_again::{Again, MayGo, finish, start_again};

pub(crate) const IDENTITY: &str = "identity";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListError {
    Identity(io::ErrorKind),
    List(RosterError),
}

impl fmt::Display for ListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Identity(why) => {
                return write!(f, "não li a identidade deste computador ({why:?})");
            }
            Self::List(RosterError::Tampered) => {
                "a lista de computadores não confere: ninguém entra até ela ser refeita"
            }
            Self::List(RosterError::Newer) => {
                "a lista de computadores é de uma versão mais nova do bridge-host: atualize-o; \
                 ninguém entra até lá, e a lista fica como estava"
            }
            Self::List(RosterError::CouldNotAsk) => {
                "não consegui perguntar pelas chaves deste computador: a lista ficou como estava"
            }
            Self::List(RosterError::AlreadyOpen) => "outro bridge-host já tem a lista aberta",
            Self::List(_) => "não consegui ler a lista de computadores",
        })
    }
}

pub fn list_at(
    folder: &Path,
    link: Option<Arc<Link>>,
    now: u64,
) -> Result<Option<Roster<Keyring>>, ListError> {
    if !has_a_list(folder) && !is_in_an_account(folder) {
        return Ok(None);
    }
    list_or_new(folder, link, now).map(Some)
}

pub fn why_it_never_opens(folder: &Path, now: u64) -> Option<String> {
    match list_at(folder, None, now) {
        Ok(_) | Err(ListError::List(RosterError::AlreadyOpen)) => None,
        Err(why) => Some(format!("A Bridge não abre neste computador: {why}.")),
    }
}

pub fn list_or_new(
    folder: &Path,
    link: Option<Arc<Link>>,
    now: u64,
) -> Result<Roster<Keyring>, ListError> {
    finish(folder, link.as_ref()).map_err(ListError::List)?;
    tidied(opened(folder, link)?, now)
}

fn opened(folder: &Path, link: Option<Arc<Link>>) -> Result<Roster<Keyring>, ListError> {
    let mut keys = Keyring::at(folder).map_err(|why| ListError::Identity(why.kind()))?;
    keys.link = link;
    Roster::open(folder, role_here(), keys).map_err(ListError::List)
}

pub fn list_as_it_is(folder: &Path) -> Result<Roster<Keyring>, ListError> {
    if !folder.join(IDENTITY).is_file() {
        return Err(ListError::Identity(io::ErrorKind::NotFound));
    }
    opened(folder, None)
}

pub fn tidied(mut list: Roster<Keyring>, now: u64) -> Result<Roster<Keyring>, ListError> {
    list.drop_the_late(now).map_err(ListError::List)?;
    let _ = delete_left_keys(&mut list);
    Ok(list)
}

#[cfg(all(target_os = "linux", debug_assertions))]
pub fn is_told_to_control() -> bool {
    std::env::var_os("KB_TEST_THIS_LINUX_CONTROLS").is_some()
}

#[cfg(not(all(target_os = "linux", debug_assertions)))]
pub const fn is_told_to_control() -> bool {
    false
}

pub fn role_here() -> Role {
    if cfg!(any(windows, target_os = "macos")) || is_told_to_control() {
        Role::Controls
    } else {
        Role::Receives
    }
}

#[derive(Clone)]
pub struct Keyring {
    secret: SecretKey,
    link: Option<Arc<Link>>,
    errand: Option<u64>,
    #[cfg(all(windows, not(feature = "keys-from-the-bridge")))]
    making: Arc<std::sync::Mutex<std::collections::BTreeSet<String>>>,
}

impl Keyring {
    pub fn at(folder: &Path) -> io::Result<Self> {
        Ok(Self {
            secret: identity_at(folder)?,
            link: None,
            errand: None,
            #[cfg(all(windows, not(feature = "keys-from-the-bridge")))]
            making: Arc::default(),
        })
    }

    pub(crate) fn beside(&self, folder: &Path) -> io::Result<Self> {
        let link = self.link.clone();
        Ok(Self {
            link,
            ..Self::at(folder)?
        })
    }

    pub const fn link(&self) -> Option<&Arc<Link>> {
        self.link.as_ref()
    }

    pub const fn secret(&self) -> &SecretKey {
        &self.secret
    }

    fn sign_as_identity(&self, text: &str) -> Vec<u8> {
        self.secret.sign(text.as_bytes()).to_bytes().to_vec()
    }
}

#[cfg(all(windows, not(feature = "keys-from-the-bridge")))]
pub(crate) fn delete_orders(_link: Option<&Arc<Link>>, of: MachineId) -> bool {
    crate::chip::ChipSigner::delete(of)
}

#[cfg(any(unix, feature = "keys-from-the-bridge"))]
pub(crate) fn delete_orders(link: Option<&Arc<Link>>, of: MachineId) -> bool {
    use crate::link::{Answer, QUICK, Question};
    let asked = Question::DeleteOrderKey { of };
    match link {
        Some(link) => link.ask_now(asked, QUICK) == Ok(Answer::Done),
        None => !cfg!(any(windows, target_os = "macos")),
    }
}

fn identity_at(folder: &Path) -> io::Result<SecretKey> {
    let path = folder.join(IDENTITY);
    match fs::File::open(&path) {
        Ok(file) => return read_identity(file),
        Err(why) if why.kind() == io::ErrorKind::NotFound => {}
        Err(why) => return Err(why),
    }
    if !folder.is_dir() {
        if let Some(parent) = folder.parent() {
            fs::create_dir_all(parent)?;
        }
        new_folder(folder)?;
    }
    let secret = SecretKey::generate();
    let next = folder.join("identity.next");
    match fs::remove_file(&next) {
        Err(why) if why.kind() != io::ErrorKind::NotFound => return Err(why),
        _ => {}
    }
    let mut file = new_file(&next)?;
    #[cfg(windows)]
    bridge_win_sys::restrict_file_to_owner(&next)?;
    file.write_all(&secret.to_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(&next, &path)?;
    sync_folder(folder)?;
    Ok(secret)
}

pub(crate) fn read_identity(file: fs::File) -> io::Result<SecretKey> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let facts = file.metadata()?;
        let is_ours = facts.uid() == rustix::process::geteuid().as_raw();
        if !is_ours || facts.mode() & 0o077 != 0 {
            return Err(io::Error::other("others can reach the identity"));
        }
    }
    let mut bytes = Vec::new();
    file.take(33).read_to_end(&mut bytes)?;
    let bytes: [u8; 32] = bytes
        .try_into()
        .map_err(|_| io::Error::other("not an identity"))?;
    Ok(SecretKey::from_bytes(&bytes))
}

#[cfg(all(windows, not(feature = "keys-from-the-bridge")))]
mod here {
    use std::collections::BTreeSet;
    use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

    use bridge_win_sys::{
        BridgeName, ChipError, confirm_public_key, create_confirm_key, delete_confirm_key,
    };

    use super::{
        Accepting, Again, Asks, ConfirmKey, CouldNotAsk, JoinKeys, Keyring, Keys, MachineId, MayGo,
        OrderKey, Roster, RosterError, start_again,
    };
    use crate::chip::{ChipSigner, yes_here};
    use crate::link::ToBridge;
    use crate::signing::NoYes;
    use crate::vouching::giving::ToVouch;

    fn held(making: &Mutex<BTreeSet<String>>) -> MutexGuard<'_, BTreeSet<String>> {
        making.lock().unwrap_or_else(PoisonError::into_inner)
    }

    impl Keyring {
        pub(crate) fn make_orders(&self) -> Option<OrderKey> {
            ChipSigner::create(self.identity()).ok()?.public()
        }
    }

    impl Keys for Keyring {
        fn asks(&self) -> Asks {
            Asks::here()
        }

        fn identity(&self) -> MachineId {
            MachineId::new(*self.secret.public().as_bytes())
        }

        fn orders(&self) -> Result<Option<OrderKey>, CouldNotAsk> {
            match ChipSigner::open(self.identity()) {
                Ok(key) => key.public().map(Some).ok_or(CouldNotAsk),
                Err(ChipError::NoKey) => Ok(None),
                Err(_) => Err(CouldNotAsk),
            }
        }

        fn confirms(&self, bridge: &str) -> Result<Option<ConfirmKey>, CouldNotAsk> {
            let name = BridgeName::new(bridge).ok_or(CouldNotAsk)?;
            match confirm_public_key(&name).map_err(|_| CouldNotAsk)? {
                None => Ok(None),
                Some(spki) => ConfirmKey::hello(spki).map(Some).ok_or(CouldNotAsk),
            }
        }

        fn sign_list(&self, text: &str) -> Option<Vec<u8>> {
            match ChipSigner::open(self.identity()) {
                Ok(key) => key.sign_list(text).map(|signature| signature.to_vec()),
                Err(ChipError::NoKey) => Some(self.sign_as_identity(text)),
                Err(_) => None,
            }
        }
    }

    impl JoinKeys for Keyring {
        async fn make_confirm(&self, name: &str) -> Option<Option<ConfirmKey>> {
            let of = self.identity();
            if matches!(ChipSigner::open(of), Err(ChipError::NoKey)) {
                ChipSigner::create(of).ok()?;
            }
            let bridge = BridgeName::new(name)?;
            let name = name.to_owned();
            let making = Arc::clone(&self.making);
            held(&making).insert(name.clone());
            let made = tokio::task::spawn_blocking(move || {
                let made = create_confirm_key(&bridge);
                held(&making).remove(&name);
                made
            });
            ConfirmKey::hello(made.await.ok()?.ok()?).map(Some)
        }

        fn start_again(
            list: &mut Roster<Self>,
            again: Again,
            is_free: MayGo<'_>,
        ) -> Result<(), RosterError> {
            start_again(list, again, is_free)
        }

        async fn accept(&self, name: &str, joining: &Accepting) -> Result<Vec<u8>, NoYes> {
            let bridge = BridgeName::new(name).ok_or(NoYes::Failed)?;
            yes_here(bridge, joining.to_sign()).await
        }

        fn asked_in(self, errand: Option<u64>) -> Self {
            Self { errand, ..self }
        }

        async fn vouch(&self, name: &str, what: &ToVouch<'_>) -> Result<Vec<u8>, NoYes> {
            let bridge = BridgeName::new(name).ok_or(NoYes::Failed)?;
            let says = |is_open| {
                if let Some((link, errand)) = self.link.as_ref().zip(self.errand) {
                    link.say(&ToBridge::Confirming { errand, is_open });
                }
            };
            says(true);
            let signed = yes_here(bridge, what.text.to_owned()).await;
            says(false);
            signed
        }

        async fn keep_confirm(&self, _name: &str) -> bool {
            true
        }

        fn delete_confirm(&self, name: &str) -> bool {
            let making = held(&self.making);
            if making.contains(name) {
                return false;
            }
            BridgeName::new(name).is_some_and(|bridge| {
                delete_confirm_key(&bridge).is_ok() && confirm_public_key(&bridge) == Ok(None)
            })
        }
    }
}

#[cfg(any(unix, feature = "keys-from-the-bridge"))]
mod here {
    use super::{
        Accepting, Again, Asks, ConfirmKey, CouldNotAsk, JoinKeys, Keyring, Keys, MachineId, MayGo,
        OrderKey, Roster, RosterError, start_again,
    };
    use crate::link::{Answer, QUICK, Question, yes_of};
    use crate::signing::{Joining, NoYes};
    use crate::vouching::giving::ToVouch;

    impl Keyring {
        pub(crate) fn make_orders(&self) -> Option<OrderKey> {
            let of = self.identity();
            self.key(Question::MakeOrderKey { of }).ok()?
        }

        fn asks_the_bridge(&self) -> bool {
            cfg!(any(windows, target_os = "macos")) || self.link.is_some()
        }

        fn ask_now(&self, what: Question) -> Result<Answer, CouldNotAsk> {
            let link = self.link.as_ref().ok_or(CouldNotAsk)?;
            link.ask_now(what, QUICK).map_err(|_| CouldNotAsk)
        }

        fn key(&self, what: Question) -> Result<Option<OrderKey>, CouldNotAsk> {
            match self.ask_now(what)? {
                Answer::Bytes(point) => key_of(point).map(Some).ok_or(CouldNotAsk),
                Answer::Nothing => Ok(None),
                Answer::Done | Answer::Failed => Err(CouldNotAsk),
            }
        }

        async fn yes(&self, what: Question) -> Result<Vec<u8>, NoYes> {
            let link = self.link.as_ref().ok_or(NoYes::Failed)?;
            yes_of(link.ask(self.errand, what).await)
        }

        async fn bytes(&self, what: Question) -> Option<Vec<u8>> {
            match self.link.as_ref()?.ask(self.errand, what).await {
                Ok(Answer::Bytes(bytes)) => Some(bytes),
                _ => None,
            }
        }
    }

    fn key_of(point: Vec<u8>) -> Option<OrderKey> {
        OrderKey::new(point.try_into().ok()?)
    }

    impl Keys for Keyring {
        fn asks(&self) -> Asks {
            Asks::here()
        }

        fn identity(&self) -> MachineId {
            MachineId::new(*self.secret.public().as_bytes())
        }

        fn orders(&self) -> Result<Option<OrderKey>, CouldNotAsk> {
            if !self.asks_the_bridge() {
                return Ok(None);
            }
            let of = self.identity();
            self.key(Question::OrderKey { of })
        }

        fn confirms(&self, bridge: &str) -> Result<Option<ConfirmKey>, CouldNotAsk> {
            if !self.asks_the_bridge() {
                return Ok(None);
            }
            let bridge = bridge.to_owned();
            let key = self.key(Question::ConfirmKey { bridge })?;
            Ok(key.map(ConfirmKey::Enclave))
        }

        fn sign_list(&self, text: &str) -> Option<Vec<u8>> {
            if !self.asks_the_bridge() {
                return Some(self.sign_as_identity(text));
            }
            let asked = Question::SignList {
                of: self.identity(),
                text: text.to_owned(),
            };
            match self.ask_now(asked).ok()? {
                Answer::Bytes(signature) => Some(signature),
                Answer::Nothing => Some(self.sign_as_identity(text)),
                Answer::Done | Answer::Failed => None,
            }
        }
    }

    impl JoinKeys for Keyring {
        async fn make_confirm(&self, name: &str) -> Option<Option<ConfirmKey>> {
            if !self.asks_the_bridge() {
                return Some(None);
            }
            let of = self.identity();
            if self.orders().ok()?.is_none() {
                key_of(self.bytes(Question::MakeOrderKey { of }).await?)?;
            }
            let bridge = name.to_owned();
            let made = self.bytes(Question::MakeConfirmKey { bridge }).await?;
            Some(Some(ConfirmKey::Enclave(key_of(made)?)))
        }

        fn start_again(
            list: &mut Roster<Self>,
            again: Again,
            is_free: MayGo<'_>,
        ) -> Result<(), RosterError> {
            start_again(list, again, is_free)
        }

        async fn accept(&self, name: &str, joining: &Accepting) -> Result<Vec<u8>, NoYes> {
            if !self.asks_the_bridge() {
                return Ok(self.sign_as_identity(&joining.to_sign()));
            }
            let asked = Question::AcceptJoin {
                bridge: name.to_owned(),
                joining: Box::new(Joining::of(joining)),
            };
            self.yes(asked).await
        }

        async fn vouch(&self, name: &str, what: &ToVouch<'_>) -> Result<Vec<u8>, NoYes> {
            let asked = Question::Vouch {
                bridge: name.to_owned(),
                by: what.by,
                joining: Box::new(Joining::of_proof(what.proof)),
            };
            self.yes(asked).await
        }

        async fn keep_confirm(&self, name: &str) -> bool {
            if !self.asks_the_bridge() {
                return true;
            }
            let Some(link) = &self.link else { return false };
            let bridge = name.to_owned();
            let kept = link
                .ask(self.errand, Question::KeepConfirmKey { bridge })
                .await;
            kept == Ok(Answer::Done)
        }

        fn delete_confirm(&self, name: &str) -> bool {
            if !self.asks_the_bridge() {
                return true;
            }
            let bridge = name.to_owned();
            self.ask_now(Question::DeleteConfirmKey { bridge }) == Ok(Answer::Done)
        }

        fn asked_in(self, errand: Option<u64>) -> Self {
            Self { errand, ..self }
        }
    }
}

#[cfg(test)]
mod tests {
    use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};

    use super::*;
    use crate::roster::tests::Folder;

    #[cfg(unix)]
    mod again;
    #[cfg(unix)]
    mod bridge;
    #[cfg(target_os = "linux")]
    mod long_away;
    #[cfg(target_os = "linux")]
    mod two_computers;
    #[cfg(target_os = "linux")]
    mod two_houses;

    #[test]
    fn the_identity_is_made_once_and_signs_as_the_card_says() {
        let folder = Folder::new();
        let first = Keyring::at(&folder.0).unwrap();
        let again = Keyring::at(&folder.0).unwrap();
        assert_eq!(first.identity(), again.identity());
        let signature = again.sign_as_identity("texto");
        let key = UnparsedPublicKey::new(&ED25519, first.identity().bytes().to_vec());
        assert!(key.verify(b"texto", &signature).is_ok());
        assert_eq!(again.asks(), Asks::here());
    }

    #[test]
    fn a_spoiled_identity_is_never_replaced_by_a_new_one() {
        let folder = Folder::new();
        Keyring::at(&folder.0).unwrap();
        let path = folder.0.join(IDENTITY);
        for spoiled in [vec![], vec![1; 31], vec![1; 33]] {
            fs::write(&path, &spoiled).unwrap();
            assert!(Keyring::at(&folder.0).is_err());
            assert_eq!(fs::read(&path).unwrap(), spoiled);
        }
    }

    #[test]
    fn without_a_list_nothing_is_made_and_a_spoiled_one_never_opens() {
        let folder = Folder::new();
        assert!(list_at(&folder.0, None, 1).unwrap().is_none());
        assert!(!folder.0.exists());
        Keyring::at(&folder.0).unwrap();
        fs::write(folder.0.join("computers.json"), "{").unwrap();
        let why = list_at(&folder.0, None, 1).err();
        assert_eq!(why, Some(ListError::List(RosterError::Tampered)));
    }

    #[test]
    fn a_list_that_never_opens_says_why_and_one_in_use_or_whole_says_nothing() {
        let folder = Folder::new();
        assert_eq!(why_it_never_opens(&folder.0, 1), None);
        let list = list_or_new(&folder.0, None, 1).unwrap();
        assert_eq!(why_it_never_opens(&folder.0, 1), None);
        fs::write(folder.0.join("computers.json"), "{").unwrap();
        assert_eq!(why_it_never_opens(&folder.0, 1), None);
        drop(list);
        let why = why_it_never_opens(&folder.0, 1).unwrap();
        assert!(why.contains("não confere"), "{why}");
        assert_eq!(fs::read(folder.0.join("computers.json")).unwrap(), b"{");
    }

    #[cfg(unix)]
    #[test]
    fn an_identity_others_can_read_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new();
        Keyring::at(&folder.0).unwrap();
        let path = folder.0.join(IDENTITY);
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(Keyring::at(&folder.0).is_err());
    }

    #[cfg(target_os = "linux")]
    async fn joined_with_a_controller(folder: &Path) -> MachineId {
        use std::sync::Mutex;

        use crate::join::tests::NOW;
        use crate::joining::tests::{Safe, joins, list_of};

        let there = Folder::new();
        assert_eq!(role_here(), Role::Receives);
        let keys = Keyring::at(folder).unwrap();
        let ours = Mutex::new(Roster::open(folder, role_here(), keys).unwrap());
        let safe = Safe::new(Role::Controls);
        let theirs = list_of(&there, &safe);
        let [joined, seen] = joins((&ours, None), &theirs, &|| NOW).await;
        assert_eq!(joined, Ok(safe.identity()));
        let mut list = ours.into_inner().unwrap();
        assert_eq!(seen, Ok(list.keys().identity()));
        let said = list.transcript_of(safe.identity()).unwrap();
        list.met(safe.identity(), &said, NOW).unwrap();
        safe.identity()
    }

    #[cfg(target_os = "linux")]
    #[tokio::test(start_paused = true)]
    async fn a_linux_joins_meets_and_opens_its_list_again_with_its_own_keys() {
        let here = Folder::new();
        let controller = joined_with_a_controller(&here.0).await;
        let now = crate::join::tests::NOW + 1;
        let again = list_at(&here.0, None, now).unwrap().unwrap();
        assert!(again.controllers().contains(&controller));
        assert_eq!(again.peers().machines().count(), 1);
    }

    #[cfg(target_os = "linux")]
    #[tokio::test(start_paused = true)]
    #[ignore = "the CI runs it to leave a list for the service"]
    async fn leaves_a_list_for_the_service() {
        let folder = std::env::var_os("KB_LIST_TO").unwrap();
        joined_with_a_controller(Path::new(&folder)).await;
    }

    #[cfg(target_os = "macos")]
    #[tokio::test(start_paused = true)]
    #[ignore = "the CI runs it to leave a list, signed by keys made in memory, for the Mac to open"]
    async fn leaves_a_list_for_the_mac() {
        use std::rc::Rc;
        use std::sync::Mutex;

        use crate::about_you::{AboutYou, Entered, Fetches};
        use crate::join::tests::NOW;
        use crate::joining::tests::{Safe, joins, list_of};
        use crate::login::Provider;

        let folder = std::env::var_os("KB_LIST_TO").unwrap();
        let keys_to = std::env::var_os("KB_KEYS_TO").unwrap();
        let folder = Path::new(&folder);
        let (there, safe) = (Folder::new(), Safe::new(Role::Controls));
        let other = Safe::new(Role::Receives);
        let ours = Mutex::new(Roster::open(folder, Role::Controls, Rc::clone(&safe)).unwrap());
        let [joined, seen] = joins((&ours, None), &list_of(&there, &other), &|| NOW).await;
        assert_eq!((joined, seen), (Ok(other.identity()), Ok(safe.identity())));
        let mut list = ours.into_inner().unwrap();
        let said = list.transcript_of(other.identity()).unwrap();
        list.met(other.identity(), &said, NOW).unwrap();
        let entered = std::env::var_os("KB_ENTERED_TO").unwrap();
        let entered = Path::new(&entered);
        fs::create_dir_all(entered).unwrap();
        let secret = safe.secret_for_tests().to_bytes();
        for folder in [folder, entered] {
            let mut identity = new_file(&folder.join(IDENTITY)).unwrap();
            identity.write_all(&secret).unwrap();
        }
        let fetches: Fetches = Box::new(|_| Box::pin(std::future::pending()));
        let about = AboutYou::at(entered, safe.identity(), Box::new(|| NOW), fetches);
        about.entered(Entered {
            account: Some("conta".to_owned()),
            with: Provider::GitHub,
            name: Some("Pessoa de Teste"),
            photo: None,
        });
        fs::write(keys_to, safe.keys_for_the_mac().to_string()).unwrap();
    }
}

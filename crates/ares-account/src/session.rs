use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ares_license::{
    Permit, PublicKey, Store, device_id, forget, now, read_file, remove_file, replace_file,
    save_device_id,
};

use crate::approvals;
use crate::client::{DeviceToken, Mac, OfferedUpdate};
use crate::events::Event;
use crate::ratings::{self, Ratings};
use crate::settings::SettingsStore;
use crate::{AppSettings, Client, DeviceKey, Failure, KeyStore, MacInfo, UserToken, keeper};

const NAME_FILE: &str = "device-name";
/// The most that the service takes at once.
const APPROVALS_PER_CALL: usize = 500;

/// Which approvals of skills the user wants to be counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Approvals {
    /// The checksums of everything that is approved now.
    Count(BTreeSet<String>),
    /// Takes back what this Mac has sent.
    TakeBack,
    /// The choice can't be read, so nothing is sent.
    Unknown,
}

/// Everything that this Mac does at the service.
pub struct Session<K> {
    client: Client,
    keys: K,
    dir: PathBuf,
    service_key: PublicKey,
    /// Held while the files change, never during a call.
    files: Mutex<()>,
    /// Held during the whole exchange about approvals, so that two don't mix.
    counting: Mutex<()>,
    approvals: Box<dyn Fn() -> Approvals + Send + Sync>,
    offered: Box<dyn Fn(OfferedUpdate) + Send + Sync>,
}

impl<K: KeyStore> Session<K> {
    pub fn new(client: Client, keys: K, dir: &Path, service_key: PublicKey) -> Self {
        Self {
            client,
            keys,
            dir: dir.to_owned(),
            service_key,
            files: Mutex::new(()),
            counting: Mutex::new(()),
            approvals: Box::new(|| Approvals::TakeBack),
            offered: Box::new(|_| {}),
        }
    }

    /// Asks this for the approvals to count, each time that this Mac connects.
    #[must_use]
    pub fn with_approvals(
        mut self,
        approvals: impl Fn() -> Approvals + Send + Sync + 'static,
    ) -> Self {
        self.approvals = Box::new(approvals);
        self
    }

    /// Gives this every update that an admin asked for, also the same one again.
    #[must_use]
    pub fn with_updates(mut self, offered: impl Fn(OfferedUpdate) + Send + Sync + 'static) -> Self {
        self.offered = Box::new(offered);
        self
    }

    /// The archive of the update that was offered, of at most `size` bytes.
    pub fn download_update(&self, size: u64) -> Result<Vec<u8>, Failure> {
        let (_, token) = self.sign_in()?;
        self.client.download_update(&token, size)
    }

    /// Then the service offers the update only after an admin has asked again.
    pub fn report_update_failure(&self, reason: &str) -> Result<(), Failure> {
        let (_, token) = self.sign_in()?;
        self.client.report_update_failure(&token, reason)
    }

    pub fn is_signed_in(&self) -> bool {
        matches!(device_id(&self.dir), Ok(Some(_)))
    }

    /// Adds this Mac to the user's license. Ask for a key first when `needs_key` says so. An
    /// interrupted try can be repeated: the same key gets the same place in the license.
    pub fn register(&self, user: &UserToken, mac: &MacInfo) -> Result<(), Failure> {
        self.client.create_license(user)?;
        let key = match self.keys.load()? {
            Some(key) => key,
            None => {
                let key = DeviceKey::generate()?;
                self.keys.save(&key)?;
                key
            }
        };
        let id = self.client.register(user, &key, mac)?;
        let _files = self.lock();
        save_device_id(&self.dir, &id)?;
        Ok(())
    }

    pub fn claim(&self, user: &UserToken, key: &str, replace: bool) -> Result<(), Failure> {
        self.client.claim(user, key, replace)
    }

    /// The name that the user gave this Mac.
    pub fn name(&self) -> Option<String> {
        let bytes = read_file(&self.dir.join(NAME_FILE)).ok()??;
        String::from_utf8(bytes).ok()
    }

    /// Gives this Mac another name. On a signed-in Mac, the service has to know it first.
    pub fn rename(&self, mac: &MacInfo) -> Result<(), Failure> {
        if self.is_signed_in() {
            let (_, token) = self.sign_in()?;
            self.client.rename(&token, mac)?;
        }
        let _files = self.lock();
        Ok(replace_file(
            &self.dir.join(NAME_FILE),
            mac.name.as_bytes(),
        )?)
    }

    /// Enters a key on a Mac that is signed in. Read the license again afterwards.
    pub fn claim_here(&self, key: &str, replace: bool) -> Result<(), Failure> {
        let (_, token) = self.sign_in()?;
        self.client.claim_here(&token, key, replace)
    }

    pub(crate) fn macs(&self, user: &UserToken) -> Result<Vec<Mac>, Failure> {
        self.client.macs(user)
    }

    pub(crate) fn remove_mac(&self, user: &UserToken, mac: &Mac) -> Result<(), Failure> {
        self.client.remove(user, mac)
    }

    /// Reads the license and the settings. A failure leaves the saved ones as they are.
    pub fn refresh(&self) -> Result<(), Failure> {
        let (id, token) = self.sign_in()?;
        self.refresh_with(&id, &token)
    }

    /// Reads the settings for everyone, for the time before sign-in.
    pub fn refresh_public_settings(&self) -> Result<(), Failure> {
        let document = self.client.settings(None)?;
        let _files = self.lock();
        match self.is_signed_in() {
            true => Ok(()),
            false => self.settings_store().save(&document, None),
        }
    }

    /// Refreshes, then listens for changes until the connection ends, a date of the license
    /// passes or something fails. `changed` runs after each change of the saved files.
    pub fn keep(&self, changed: &dyn Fn()) -> Result<(), Failure> {
        let (id, token) = match self.sign_in() {
            Err(Failure::Removed) => {
                changed();
                return Err(Failure::Removed);
            }
            result => result?,
        };
        self.refresh_with(&id, &token)?;
        changed();
        self.look_for_update(&token);
        let events = self.client.events(&token, self.longest(&id))?;
        for event in events {
            match event {
                Event::Changed => self.refresh_with(&id, &token)?,
                Event::Ratings => self.refresh_ratings(&id, &token),
                // Nothing has changed here. A lost answer is made up for by the next one.
                Event::Ping => {
                    let _ = self.client.pong(&token);
                    continue;
                }
                Event::Removed => self.forget_this_mac()?,
            }
            changed();
            match event {
                Event::Removed => return Err(Failure::Removed),
                Event::Changed => self.look_for_update(&token),
                Event::Ratings | Event::Ping => {}
            }
        }
        Ok(())
    }

    /// A failure must not end the connection. The next one asks again.
    fn look_for_update(&self, token: &DeviceToken) {
        if let Ok(Some(update)) = self.client.offered_update(token) {
            (self.offered)(update);
        }
    }

    /// Gives up the place in the license, then deletes everything about it on this Mac. With
    /// `even_offline`, it is deleted here also when the service can't be told.
    pub fn sign_out(&self, even_offline: bool) -> Result<(), Failure> {
        let left = self
            .sign_in()
            .and_then(|(_, token)| self.client.leave(&token));
        match left {
            Ok(()) | Err(Failure::Removed | Failure::SignedOut) => {}
            Err(_) if even_offline => {}
            Err(failure) => return Err(failure),
        }
        self.forget_this_mac()
    }

    /// What the saved license allows, also in a build that doesn't check it.
    pub fn permit(&self) -> Permit {
        self.permit_at(now())
    }

    pub fn permit_at(&self, now: i64) -> Permit {
        match device_id(&self.dir) {
            Ok(Some(id)) => self.store(&id).permit(now),
            Ok(None) => ares_license::Decision::NoLicense.into(),
            Err(_) => ares_license::Decision::Damaged.into(),
        }
    }

    pub fn settings(&self) -> AppSettings {
        let id = device_id(&self.dir).ok().flatten();
        self.settings_store().load(id.as_deref())
    }

    /// Only the service itself can say that a Mac was removed: it answers so after it has
    /// checked the signature of this Mac's key.
    fn sign_in(&self) -> Result<(String, DeviceToken), Failure> {
        let id = device_id(&self.dir)?.ok_or(Failure::SignedOut)?;
        let key = self.keys.load()?.ok_or(Failure::SignedOut)?;
        match self.client.sign_in(&id, &key) {
            Ok(token) => Ok((id, token)),
            Err(Failure::Removed) => {
                self.forget_this_mac()?;
                Err(Failure::Removed)
            }
            Err(failure) => Err(failure),
        }
    }

    fn refresh_with(&self, id: &str, token: &DeviceToken) -> Result<(), Failure> {
        let license = self.client.license(token)?;
        {
            let _files = self.lock();
            self.require(id)?;
            self.store(id).save(&license)?;
        }
        let settings = self.client.settings(Some(token))?;
        {
            let _files = self.lock();
            self.require(id)?;
            self.settings_store().save(&settings, Some(id))?;
        }
        self.refresh_ratings(id, token);
        // Like the ratings, this must not stop the license from being read.
        let _ = self.exchange_approvals(id, token);
        Ok(())
    }

    /// Sends what the user has approved, or takes it back, and reads the new numbers.
    pub fn share_approvals(&self) -> Result<(), Failure> {
        let (id, token) = self.sign_in()?;
        self.exchange_approvals(&id, &token)
    }

    fn exchange_approvals(&self, id: &str, token: &DeviceToken) -> Result<(), Failure> {
        let _counting = self.counting.lock().unwrap_or_else(PoisonError::into_inner);
        let sent = self.send_approvals(id, token);
        let counts = self.client.skill_approvals(token)?;
        let _files = self.lock();
        self.require(id)?;
        approvals::save_counts(&self.dir, &counts, &self.service_key, id)?;
        sent
    }

    /// An older version of a skill stays counted: the user has approved it.
    fn send_approvals(&self, id: &str, token: &DeviceToken) -> Result<(), Failure> {
        let mut sent = approvals::sent(&self.dir);
        let (open, withdraw) = match (self.approvals)() {
            Approvals::Unknown => return Ok(()),
            Approvals::TakeBack => (sent.iter().cloned().collect(), true),
            Approvals::Count(all) => (all.difference(&sent).cloned().collect::<Vec<_>>(), false),
        };
        for part in open.chunks(APPROVALS_PER_CALL) {
            self.client.count_approvals(token, part, withdraw)?;
            match withdraw {
                true => sent.retain(|checksum| !part.contains(checksum)),
                false => sent.extend(part.iter().cloned()),
            }
            let _files = self.lock();
            self.require(id)?;
            approvals::save_sent(&self.dir, &sent)?;
        }
        Ok(())
    }

    /// A failure leaves the saved list as it is, and must not stop the license from being read.
    /// The next connection tries again.
    fn refresh_ratings(&self, id: &str, token: &DeviceToken) {
        let _ = self.read_ratings(id, token);
    }

    fn read_ratings(&self, id: &str, token: &DeviceToken) -> Result<(), Failure> {
        let mut list = ratings::load(&self.dir);
        let before = list.revision;
        let mut is_new = false;
        loop {
            match self.client.ratings(token, list.revision) {
                Ok(page) => {
                    if !list.apply(&page, &self.service_key, id)? {
                        break;
                    }
                }
                // The service doesn't know this revision. The old list stays until the new one
                // is complete.
                Err(failure) if failure.is(409, "conflict") && !is_new => {
                    list = Ratings::default();
                    is_new = true;
                }
                Err(failure) => return Err(failure),
            }
        }
        if list.revision == before && !is_new {
            return Ok(());
        }
        let _files = self.lock();
        self.require(id)?;
        Ok(ratings::save(&self.dir, &mut list)?)
    }

    /// The user may have signed out while the service was answering.
    fn require(&self, id: &str) -> Result<(), Failure> {
        match device_id(&self.dir)?.as_deref() == Some(id) {
            true => Ok(()),
            false => Err(Failure::SignedOut),
        }
    }

    fn forget_this_mac(&self) -> Result<(), Failure> {
        let _files = self.lock();
        forget(&self.dir)?;
        self.settings_store().forget()?;
        ratings::forget(&self.dir)?;
        approvals::forget(&self.dir)?;
        remove_file(&self.dir.join(NAME_FILE))?;
        self.keys.delete()
    }

    fn longest(&self, id: &str) -> Duration {
        let now = now();
        let license = self.store(id).permit(now).license;
        keeper::until_next_date(license.as_ref(), now)
    }

    fn store(&self, id: &str) -> Store {
        Store::new(&self.dir, self.service_key.clone(), id)
    }

    fn settings_store(&self) -> SettingsStore<'_> {
        SettingsStore {
            dir: &self.dir,
            key: &self.service_key,
        }
    }

    fn lock(&self) -> MutexGuard<'_, ()> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

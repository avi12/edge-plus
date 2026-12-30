//! The accounts of every profile, and the end of their tokens.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{Builder, JoinHandle};

use super::account::{ChatgptAccount, LONGEST_TOKEN_USE};
use crate::service_network::site::ProfileId;
use crate::stop::StopSource;

/// Dropping it wipes every token.
#[derive(Default)]
pub(crate) struct ChatgptAccounts {
    by_profile: Mutex<HashMap<ProfileId, Arc<ChatgptAccount>>>,
    /// Each waits for the end of one token's time.
    timers: Mutex<Vec<JoinHandle<()>>>,
    ending: StopSource,
}

impl ChatgptAccounts {
    pub(crate) fn of(&self, profile: ProfileId) -> Arc<ChatgptAccount> {
        Arc::clone(self.by_profile().entry(profile).or_default())
    }

    pub(crate) fn forget(&self, profile: ProfileId) {
        let account = self.by_profile().remove(&profile);
        // Outside of the lock: a change of its voice may be under way, which ends with it.
        drop(account);
    }

    pub(crate) fn forget_all(&self) {
        let accounts = std::mem::take(&mut *self.by_profile());
        drop(accounts);
    }

    /// Has the sign-in that `account` just looked up forgotten when its time is over, also when nobody
    /// reads any more.
    pub(super) fn forget_in_time(&self, account: &Arc<ChatgptAccount>) {
        let ending = self.ending.token();
        let account = Arc::downgrade(account);
        let timer = Builder::new()
            .name("sign-in timer".to_owned())
            .spawn(move || {
                let is_ending = ending.wait(LONGEST_TOKEN_USE);
                if !is_ending && let Some(account) = account.upgrade() {
                    account.forget_old_sign_in();
                }
            });
        let mut timers = self.timers();
        timers.retain(|timer| !timer.is_finished());
        // Without a thread it still isn't used any longer, and is wiped at the next text.
        timers.extend(timer);
    }

    fn by_profile(&self) -> MutexGuard<'_, HashMap<ProfileId, Arc<ChatgptAccount>>> {
        self.by_profile
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn timers(&self) -> MutexGuard<'_, Vec<JoinHandle<()>>> {
        self.timers.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for ChatgptAccounts {
    fn drop(&mut self) {
        self.ending.stop();
        for timer in self.timers().drain(..) {
            // One that panicked has ended too.
            let _ended = timer.join();
        }
    }
}

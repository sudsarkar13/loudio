//! The sign-in to GitHub, in the system's own store for passwords: the keychain
//! on a Mac, the Credential Manager on Windows, the keyring on Linux. Never in a
//! file. Where there is no such store, Loudio does not sign in.

use anyhow::Result;

/// The name it has there, for the person to find it.
const SERVICE: &str = "Loudio: GitHub";
const ACCOUNT: &str = "hindsight";

fn service() -> &'static str {
    if super::github::is_test() { "Loudio test: GitHub" } else { SERVICE }
}

pub async fn read() -> Result<Option<Vec<u8>>> {
    store::read().await
}

pub async fn write(key: &[u8]) -> Result<()> {
    store::write(key).await
}

/// Nothing there is as good.
pub async fn delete() -> Result<()> {
    store::delete().await
}

#[cfg(target_os = "macos")]
mod store {
    use anyhow::{Context, Result};
    use security_framework::passwords::{delete_generic_password, get_generic_password, set_generic_password};

    use super::{service, ACCOUNT};

    /// `errSecItemNotFound`.
    const NOT_THERE: i32 = -25300;

    /// macOS may ask the person first, so it must not hold up anything else.
    async fn aside<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
        tokio::task::spawn_blocking(work).await.context("The keychain did not answer")?
    }

    pub async fn read() -> Result<Option<Vec<u8>>> {
        aside(|| match get_generic_password(service(), ACCOUNT) {
            Ok(key) => Ok(Some(key)),
            Err(error) if error.code() == NOT_THERE => Ok(None),
            Err(error) => Err(error).context("The keychain could not be read"),
        })
        .await
    }

    pub async fn write(key: &[u8]) -> Result<()> {
        let key = key.to_vec();
        aside(move || set_generic_password(service(), ACCOUNT, &key).context("The sign-in could not be kept in the keychain")).await
    }

    pub async fn delete() -> Result<()> {
        aside(|| match delete_generic_password(service(), ACCOUNT) {
            Err(error) if error.code() != NOT_THERE => Err(error).context("The sign-in could not be taken out of the keychain"),
            _ => Ok(()),
        })
        .await
    }
}

#[cfg(target_os = "windows")]
mod store {
    use anyhow::{Context, Result};
    use windows::{
        core::{PCWSTR, PWSTR},
        Win32::{
            Foundation::ERROR_NOT_FOUND,
            Security::Credentials::{CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC},
        },
    };

    use super::{service, ACCOUNT};

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn is_not_there(error: &windows::core::Error) -> bool {
        error.code() == ERROR_NOT_FOUND.to_hresult()
    }

    pub async fn read() -> Result<Option<Vec<u8>>> {
        let name = wide(service());
        let mut found: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `name` ends with a zero and outlives the call. On success Windows
        // gives a credential that stays valid until `CredFree`, after its copy.
        unsafe {
            match CredReadW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None, &mut found) {
                Ok(()) => {
                    let (start, length) = ((*found).CredentialBlob, (*found).CredentialBlobSize as usize);
                    let key = if start.is_null() { Vec::new() } else { std::slice::from_raw_parts(start, length).to_vec() };
                    CredFree(found as *const _);
                    Ok(Some(key))
                }
                Err(error) if is_not_there(&error) => Ok(None),
                Err(error) => Err(error).context("The Credential Manager could not be read"),
            }
        }
    }

    pub async fn write(key: &[u8]) -> Result<()> {
        let (mut name, mut account, mut key) = (wide(service()), wide(ACCOUNT), key.to_vec());
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_mut_ptr()),
            CredentialBlobSize: key.len() as u32,
            CredentialBlob: key.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            UserName: PWSTR(account.as_mut_ptr()),
            ..Default::default()
        };
        // SAFETY: everything it points to lives until the end of this function.
        unsafe { CredWriteW(&credential, 0) }.context("The sign-in could not be kept in the Credential Manager")
    }

    pub async fn delete() -> Result<()> {
        let name = wide(service());
        // SAFETY: `name` ends with a zero and outlives the call.
        match unsafe { CredDeleteW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None) } {
            Err(error) if !is_not_there(&error) => Err(error).context("The sign-in could not be taken out of the Credential Manager"),
            _ => Ok(()),
        }
    }
}

/// The Secret Service, which GNOME Keyring and KWallet both answer to.
#[cfg(target_os = "linux")]
mod store {
    use std::{collections::HashMap, time::Duration};

    use anyhow::{anyhow, ensure, Context, Result};
    use futures_util::StreamExt;
    use zbus::{
        zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value},
        Connection, Proxy,
    };

    use super::{service, ACCOUNT};

    const BUS: &str = "org.freedesktop.secrets";
    const ROOT: &str = "/org/freedesktop/secrets";
    const LOGIN: &str = "/org/freedesktop/secrets/aliases/default";
    /// The person may have to type the keyring's password.
    const PATIENCE: Duration = Duration::from_secs(120);

    /// The session it was made for, nothing for a session without encryption, the
    /// secret, and what it is.
    type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

    struct Keyring {
        bus: Connection,
        session: OwnedObjectPath,
    }

    impl Keyring {
        async fn open() -> Result<Self> {
            let bus = Connection::session().await.context("This computer's keyring did not answer")?;
            let root = Proxy::new(&bus, BUS, ROOT, "org.freedesktop.Secret.Service").await?;
            // It goes over this person's own bus only, so "plain" is what most use.
            let (_, session): (OwnedValue, OwnedObjectPath) = root
                .call("OpenSession", &("plain", Value::from("")))
                .await
                .context("This computer has no keyring that Loudio may use, so it cannot keep the sign-in")?;
            Ok(Self { bus, session })
        }

        async fn at<'a>(&'a self, path: &'a str, interface: &'a str) -> Result<Proxy<'a>> {
            Ok(Proxy::new(&self.bus, BUS, path, interface).await?)
        }

        /// Lets the keyring ask the person, where it has to.
        async fn ask(&self, prompt: OwnedObjectPath) -> Result<()> {
            if prompt.as_str() == "/" {
                return Ok(());
            }
            let prompt = self.at(prompt.as_str(), "org.freedesktop.Secret.Prompt").await?.to_owned();
            let mut answers = prompt.receive_signal("Completed").await?;
            prompt.call::<_, _, ()>("Prompt", &("",)).await?;
            let answer = tokio::time::timeout(PATIENCE, answers.next()).await.context("The keyring was not unlocked")?;
            let answer = answer.ok_or_else(|| anyhow!("The keyring did not answer"))?;
            let (is_refused, _): (bool, OwnedValue) = answer.body().deserialize()?;
            ensure!(!is_refused, "The keyring was not unlocked");
            Ok(())
        }

        async fn unlock(&self, path: &str) -> Result<()> {
            let root = self.at(ROOT, "org.freedesktop.Secret.Service").await?;
            let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) = root.call("Unlock", &(vec![ObjectPath::try_from(path)?],)).await?;
            self.ask(prompt).await
        }

        async fn find(&self) -> Result<Option<OwnedObjectPath>> {
            let root = self.at(ROOT, "org.freedesktop.Secret.Service").await?;
            let (open, locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) = root.call("SearchItems", &(named(),)).await?;
            if let Some(item) = open.into_iter().next() {
                return Ok(Some(item));
            }
            let Some(item) = locked.into_iter().next() else { return Ok(None) };
            self.unlock(item.as_str()).await?;
            Ok(Some(item))
        }
    }

    fn named() -> HashMap<&'static str, &'static str> {
        HashMap::from([("service", service()), ("account", ACCOUNT)])
    }

    pub async fn read() -> Result<Option<Vec<u8>>> {
        let keyring = Keyring::open().await?;
        let Some(item) = keyring.find().await? else { return Ok(None) };
        let item = keyring.at(item.as_str(), "org.freedesktop.Secret.Item").await?;
        let (secret,): (Secret,) = item.call("GetSecret", &(&keyring.session,)).await.context("The keyring could not be read")?;
        Ok(Some(secret.2))
    }

    pub async fn write(key: &[u8]) -> Result<()> {
        let keyring = Keyring::open().await?;
        keyring.unlock(LOGIN).await?;
        let properties: HashMap<&str, Value> = HashMap::from([
            ("org.freedesktop.Secret.Item.Label", Value::from(service())),
            ("org.freedesktop.Secret.Item.Attributes", Value::from(named())),
        ]);
        let secret: Secret = (keyring.session.clone(), Vec::new(), key.to_vec(), "application/json".into());
        let collection = keyring.at(LOGIN, "org.freedesktop.Secret.Collection").await?;
        let (_, prompt): (OwnedObjectPath, OwnedObjectPath) =
            collection.call("CreateItem", &(properties, secret, true)).await.context("The sign-in could not be kept in the keyring")?;
        keyring.ask(prompt).await
    }

    pub async fn delete() -> Result<()> {
        let keyring = Keyring::open().await?;
        let Some(item) = keyring.find().await? else { return Ok(()) };
        let item = keyring.at(item.as_str(), "org.freedesktop.Secret.Item").await?;
        let prompt: OwnedObjectPath = item.call("Delete", &()).await.context("The sign-in could not be taken out of the keyring")?;
        keyring.ask(prompt).await
    }
}

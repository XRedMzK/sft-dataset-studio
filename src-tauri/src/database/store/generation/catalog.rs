use super::*;
use sha2::{Digest, Sha256};

struct Saved {
    config: Provider,
    slot: Option<String>,
    credential: Option<String>,
}
fn saved(db: &Connection, id: &str) -> Result<Saved> {
    let (config, slot, credential): (String, _, _) = db
        .query_row(
            "SELECT config,slot,credential FROM ai_providers WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or(Conflict)?;
    let config: Provider = decode(&config)?;
    if config.id != id {
        return Err(Conflict);
    }
    config.validate().map_err(Invalid)?;
    Ok(Saved {
        config,
        slot,
        credential,
    })
}
pub(in crate::database::store) fn provider(db: &Connection, id: &str) -> Result<Provider> {
    Ok(saved(db, id)?.config)
}
pub(super) fn list(db: &Connection) -> Result<Value> {
    let mut providers = Vec::new();
    let mut q = db.prepare("SELECT id FROM ai_providers ORDER BY rowid")?;
    for id in q.query_map([], |r| r.get::<_, String>(0))? {
        let v = saved(db, &id?)?;
        providers.push(json!({"config":v.config,"credential":v.credential}));
    }
    let mut prompts = builtins();
    let mut q=db.prepare("SELECT template FROM ai_prompts p WHERE version=(SELECT max(version) FROM ai_prompts WHERE id=p.id) ORDER BY rowid")?;
    for text in q.query_map([], |r| r.get::<_, String>(0))? {
        prompts.push(decode(&text?)?)
    }
    Ok(json!({"providers":providers,"prompts":prompts}))
}
pub(super) fn prompt(db: &Connection, id: &str, version: u32) -> Result<Prompt> {
    let p = if let Some(b) = builtins()
        .into_iter()
        .find(|b| b.id == id && b.version == version)
    {
        b
    } else {
        let text: String = db
            .query_row(
                "SELECT template FROM ai_prompts WHERE id=?1 AND version=?2",
                params![id, version],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Conflict)?;
        decode(&text)?
    };
    if p.id != id || p.version != version {
        return Err(Conflict);
    }
    p.validate().map_err(Invalid)?;
    Ok(p)
}
pub(super) fn save_prompt(db: &mut SqliteStore, mut p: Prompt) -> Result<Value> {
    p.validate().map_err(Invalid)?;
    db.write(|db| {
        if p.id.is_empty() {
            p.id = uid();
            p.version = 1;
        } else {
            let previous = prompt(db, &p.id, p.version)?;
            if Uuid::parse_str(&p.id).is_err() || previous.task != p.task {
                return Err(Invalid("prompt"));
            }
            let current: u32 = db.query_row(
                "SELECT max(version) FROM ai_prompts WHERE id=?1",
                [&p.id],
                |r| r.get(0),
            )?;
            if p.version != current {
                return Err(Conflict);
            }
            p.version += 1;
        }
        db.execute(
            "INSERT INTO ai_prompts VALUES(?1,?2,?3)",
            params![p.id, p.version, encode(&p)?],
        )?;
        Ok(json!(p))
    })
}

// A fresh slot per rotation makes rollback safe. Bind a stored key to its URL.
fn account(p: &Provider, slot: &str) -> String {
    format!(
        "{:x}",
        Sha256::digest(format!("{}\n{}\n{}", p.id, p.endpoint, slot))
    )
}
#[cfg(feature = "desktop")]
fn vault(account: &str) -> Result<keyring::Entry> {
    keyring::Entry::new("studio.sftdataset.app", account).map_err(|_| Invalid("credential"))
}
impl GenerationSession {
    pub(in crate::database::store) fn check_text(&self, text: &str) -> Result<()> {
        if sensitive(text, None) || self.keys.values().any(|k| text.contains(k.as_str())) {
            return Err(Invalid("secret"));
        }
        Ok(())
    }
    fn put(&mut self, account: String, key: Secret) -> &'static str {
        #[cfg(feature = "desktop")]
        let persisted =
            !self.ephemeral && vault(&account).is_ok_and(|v| v.set_password(&key).is_ok());
        #[cfg(not(feature = "desktop"))]
        let persisted = false;
        self.keys.insert(account, key);
        if persisted { "vault" } else { "session" }
    }
    fn get(&mut self, s: &Saved) -> Result<Option<Secret>> {
        let Some(slot) = &s.slot else {
            return if s.credential.is_none() {
                Ok(None)
            } else {
                Err(Invalid("credential"))
            };
        };
        let id = account(&s.config, slot);
        if let Some(key) = self.keys.get(&id) {
            return Ok(Some(key.clone()));
        }
        #[cfg(feature = "desktop")]
        if !self.ephemeral && s.credential.as_deref() == Some("vault") {
            let key = Secret::new(
                vault(&id)?
                    .get_password()
                    .map_err(|_| Invalid("credential"))?,
            );
            self.keys.insert(id, key.clone());
            return Ok(Some(key));
        }
        Err(Invalid("credential"))
    }
    fn forget(&mut self, s: &Saved) -> Result<()> {
        if let Some(slot) = &s.slot {
            let id = account(&s.config, slot);
            if s.credential.as_deref() == Some("vault") {
                if self.ephemeral {
                    return Err(Invalid("credential"));
                }
                #[cfg(feature = "desktop")]
                match vault(&id)?.delete_credential() {
                    Ok(()) | Err(keyring::Error::NoEntry) => (),
                    Err(_) => return Err(Invalid("credential")),
                }
                #[cfg(not(feature = "desktop"))]
                return Err(Invalid("credential"));
            }
            self.keys.remove(&id);
        }
        Ok(())
    }
    pub(in crate::database::store) fn client(
        &mut self,
        db: &Connection,
        id: &str,
    ) -> Result<Transport> {
        let s = saved(db, id)?;
        let key = self.get(&s)?;
        self.check_text(&encode(&s.config)?)?;
        Transport::new(s.config, key).map_err(Invalid)
    }
    pub(super) fn save(
        &mut self,
        db: &mut SqliteStore,
        mut p: Provider,
        key: Option<Secret>,
        clear: bool,
    ) -> Result<Value> {
        p.validate().map_err(Invalid)?;
        let _lock = runner::lease(&db.db)?;
        let old = if p.id.is_empty() {
            p.id = uid();
            None
        } else {
            Some(saved(&db.db, &p.id)?)
        };
        let config = encode(&p)?;
        self.check_text(&config)?;
        if let Some(k) = &key
            && (k.is_empty()
                || k.len() > 8192
                || !k.bytes().all(|c| c.is_ascii_graphic())
                || config.contains(k.as_str())
                || clear)
        {
            return Err(Invalid("secret"));
        }
        let keep = !clear && key.is_none();
        if keep
            && let Some(s) = &old
            && s.slot.is_some()
        {
            if s.config.endpoint != p.endpoint || s.config.api != p.api {
                return Err(Invalid("keyEndpoint"));
            }
            self.get(s)?;
            self.check_text(&config)?;
        }
        let (slot, credential) = if let Some(key) = key {
            let slot = uid();
            let storage = self.put(account(&p, &slot), key);
            (Some(slot), Some(storage.to_string()))
        } else if keep && let Some(s) = &old {
            (s.slot.clone(), s.credential.clone())
        } else {
            (None, None)
        };
        let next = Saved {
            config: p,
            slot,
            credential,
        };
        let write=db.write(|db|{
            db.execute("INSERT INTO ai_providers(id,config,slot,credential) VALUES(?1,?2,?3,?4)
                    ON CONFLICT(id) DO UPDATE SET config=excluded.config,slot=excluded.slot,credential=excluded.credential",
                    params![next.config.id,config,next.slot,next.credential])?;
            if !keep && let Some(s)=&old {self.forget(s)?}
            Ok(())
        });
        if let Err(e) = write {
            if !keep {
                let _ = self.forget(&next);
            }
            return Err(e);
        }
        Ok(json!({"config":next.config,"credential":next.credential}))
    }
    pub(super) fn remove(&mut self, db: &mut SqliteStore, id: &str) -> Result<Value> {
        let _lock = runner::lease(&db.db)?;
        let s = saved(&db.db, id)?;
        db.write(|db| {
            db.execute("DELETE FROM ai_providers WHERE id=?1", [id])?;
            self.forget(&s)?;
            Ok(json!(true))
        })
    }
}

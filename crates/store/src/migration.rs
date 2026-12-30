use crate::{Changes, Selection, Store};
use anyhow::{Result, ensure};

impl Store {
    /// Copy a quiescent namespace and verify the resulting records before switching configuration.
    pub async fn migrate(&self, target: &Store) -> Result<usize> {
        let prefix = format!("{}/", self.config.namespace);
        let source = self.database().await?;
        let destination = target.database().await?;
        let target_prefix = format!("{}/", target.config.namespace);
        let names = source.namespaces(&prefix).await?;
        ensure!(!names.is_empty(), "Source store is empty");
        for name in destination.namespaces(&target_prefix).await? {
            let source_name = format!("{prefix}{}", &name[target_prefix.len()..]);
            ensure!(
                names.contains(&source_name),
                "Destination has an unrelated addon namespace"
            );
        }
        let mut count = 0;
        for name in names {
            let addon = &name[prefix.len()..];
            let original = self.read(addon, Selection::All).await?;
            let mut current = target.read(addon, Selection::All).await?;
            for (key, value) in &current.records {
                ensure!(
                    original.records.get(key) == Some(value),
                    "Destination contains conflicting records for {addon}"
                );
            }
            let mut changes = Changes::new();
            for (key, value) in &original.records {
                if !current.records.contains_key(key) {
                    changes.insert(key.clone(), Some(value.clone()));
                }
                if changes.len() == 128 {
                    target.commit(addon, current.revision, &changes).await?;
                    current.revision += 1;
                    changes.clear();
                }
            }
            target.commit(addon, current.revision, &changes).await?;
            let copied = target.read(addon, Selection::All).await?;
            ensure!(
                original.records == copied.records,
                "Migration verification failed for {addon}"
            );
            ensure!(
                self.read(addon, Selection::All).await?.revision == original.revision,
                "Source changed during migration"
            );
            count += copied.records.len();
        }

        Ok(count)
    }
}

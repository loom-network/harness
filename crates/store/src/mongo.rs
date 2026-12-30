use crate::{Changes, Config, Database, Selection, Snapshot};
use anyhow::{Context, Result, ensure};
use async_trait::async_trait;
use futures_util::TryStreamExt;
use mongodb::{
    Client, Collection,
    bson::{Document, doc},
};

pub struct Mongo {
    collection: Collection<Document>,
}

impl Mongo {
    pub async fn connect(config: &Config) -> Result<Self> {
        let client = Client::with_uri_str(config.url()?)
            .await
            .map_err(|_| anyhow::anyhow!("Invalid MongoDB connection"))?;
        let database = match &config.database {
            Some(name) => client.database(name),
            None => client
                .default_database()
                .context("Specify a MongoDB database")?,
        };
        database
            .run_command(doc! {"ping": 1})
            .await
            .map_err(|_| anyhow::anyhow!("Cannot connect to MongoDB"))?;
        Ok(Self {
            collection: database.collection("harness_store"),
        })
    }
}

// MongoDB paths cannot contain literal dots. Encode the separator and the escape
// character so keys remain reversible and cannot address another field.
fn escape(key: &str) -> String {
    key.replace('%', "%25").replace('.', "%2E")
}

fn unescape(key: &str) -> String {
    key.replace("%2E", ".").replace("%25", "%")
}

#[async_trait]
impl Database for Mongo {
    async fn namespaces(&self, prefix: &str) -> Result<Vec<String>> {
        let mut cursor = self
            .collection
            .find(doc! {})
            .projection(doc! {"_id":1})
            .await?;
        let mut names = Vec::new();
        while let Some(row) = cursor.try_next().await? {
            let name = row.get_str("_id")?;
            if name.starts_with(prefix) {
                names.push(name.to_owned());
            }
        }
        Ok(names)
    }

    async fn read(&self, namespace: &str, selection: Selection<'_>) -> Result<Snapshot> {
        let mut request = self.collection.find_one(doc! {"_id":namespace});
        if let Selection::Keys(keys) = selection {
            let mut fields = doc! {"revision":1};
            for key in keys {
                fields.insert(format!("records.{}", escape(key)), 1);
            }
            request = request.projection(fields);
        } else if let Selection::Key(key) = selection {
            let mut fields = doc! {"revision":1};
            fields.insert(format!("records.{}", escape(key)), 1);
            request = request.projection(fields);
        }
        let Some(row) = request.await? else {
            return Ok(Snapshot::default());
        };
        let mut snapshot = Snapshot {
            revision: row.get_i64("revision")?,
            ..Snapshot::default()
        };
        if let Ok(fields) = row.get_document("records") {
            for (name, payload) in fields {
                let key = unescape(name);
                if selection.includes(&key) {
                    snapshot.records.insert(
                        key,
                        serde_json::from_str(payload.as_str().context("Invalid MongoDB record")?)?,
                    );
                }
            }
        }
        Ok(snapshot)
    }

    async fn commit(&self, namespace: &str, revision: i64, changes: &Changes) -> Result<()> {
        let mut set = Document::new();
        let mut unset = Document::new();
        for (key, value) in changes {
            let path = format!("records.{}", escape(key));
            if let Some(record) = value {
                set.insert(path, serde_json::to_string(record)?);
            } else {
                unset.insert(path, 1);
            }
        }
        let mut update = doc! {"$inc": {"revision":1_i64}};
        if !set.is_empty() {
            update.insert("$set", set);
        }
        if !unset.is_empty() {
            update.insert("$unset", unset);
        }
        let result = self
            .collection
            .update_one(doc! {"_id":namespace, "revision":revision}, update)
            .upsert(revision == 0)
            .await?;
        ensure!(
            result.modified_count == 1 || result.upserted_id.is_some(),
            "Concurrent store write"
        );
        Ok(())
    }
}

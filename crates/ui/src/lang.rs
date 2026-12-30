use crate::{Text, mini::Template};
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeMap, path::Path, sync::Arc};

pub type Entries = BTreeMap<String, String>;
pub type Locales = BTreeMap<String, Entries>;

#[derive(Default, Clone)]
pub struct Catalog(Arc<Locales>);

fn normalize(locale: &str) -> String {
    locale.to_ascii_lowercase().replace('-', "_")
}

fn validate_locale(locale: &str) -> Result<()> {
    ensure!(
        !locale.is_empty()
            && locale.len() <= 16
            && locale.split('_').all(|part| !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())),
        "Invalid locale {locale}"
    );
    Ok(())
}

fn validate(entries: &Entries) -> Result<()> {
    ensure!(entries.len() <= 1024, "Too many language entries");
    for (key, value) in entries {
        ensure!(
            !key.is_empty()
                && key.len() <= 96
                && key
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"_.-".contains(&c)),
            "Invalid language key {key}"
        );
        ensure!(value.len() <= 4096, "Language entry too long: {key}");
    }
    Ok(())
}

fn read(directory: &Path, locales: &mut Locales) -> Result<()> {
    if !directory.try_exists()? {
        return Ok(());
    }
    for file in std::fs::read_dir(directory)? {
        let entry = file?;
        let path = entry.path();
        if !entry.file_type()?.is_file() || path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let locale = path
            .file_stem()
            .and_then(|s| s.to_str())
            .context("Invalid locale")?;
        let locale = normalize(locale);
        validate_locale(&locale)?;
        ensure!(
            path.metadata()?.len() <= 128 * 1024,
            "Language file too large"
        );
        let data: Entries = serde_json::from_slice(&std::fs::read(&path)?)
            .with_context(|| format!("Invalid language file {}", path.display()))?;
        validate(&data)?;
        locales.entry(locale).or_default().extend(data);
    }
    Ok(())
}

impl Catalog {
    pub fn core(directory: Option<&Path>) -> Result<Self> {
        let mut locales = Locales::new();
        locales.insert(
            "en_us".into(),
            serde_json::from_str(include_str!("../lang/en_us.json"))?,
        );
        locales.insert(
            "es_es".into(),
            serde_json::from_str(include_str!("../lang/es_es.json"))?,
        );
        if let Some(dir) = directory {
            read(dir, &mut locales)?;
        }
        Ok(Self(Arc::new(locales)))
    }

    pub fn addon(bundled: Locales, directory: &Path, overrides: &Path) -> Result<Self> {
        let mut defaults = Locales::new();
        for (locale, entries) in bundled {
            let locale = normalize(&locale);
            validate_locale(&locale)?;
            validate(&entries)?;
            defaults.entry(locale).or_default().extend(entries);
        }
        read(directory, &mut defaults)?;
        read(overrides, &mut defaults)?;
        Ok(Self(Arc::new(defaults)))
    }

    pub fn entries(&self, locale: Option<&str>) -> Entries {
        let locale = normalize(locale.unwrap_or("en_us"));
        let mut result = Entries::new();
        if let Some(defaults) = self.0.get("en_us") {
            result = defaults.clone();
        }
        if let Some((language, _)) = locale.split_once('_')
            && let Some(entries) = self.0.get(language)
        {
            result.extend(entries.clone());
        }
        if locale != "en_us"
            && let Some(entries) = self.0.get(&locale)
        {
            result.extend(entries.clone());
        }
        result
    }

    pub fn plain_for(&self, locale: Option<&str>, key: &str) -> String {
        self.lookup(locale, key).unwrap_or(key).to_owned()
    }

    pub fn plain(&self, key: &str) -> String {
        self.raw(None, key, &[])
    }

    fn lookup(&self, locale: Option<&str>, key: &str) -> Option<&str> {
        let locale = normalize(locale.unwrap_or("en_us"));
        [
            &locale[..],
            locale.split('_').next().unwrap_or_default(),
            "en_us",
        ]
        .into_iter()
        .find_map(|name| self.0.get(name)?.get(key).map(String::as_str))
    }

    pub fn raw(&self, locale: Option<&str>, key: &str, values: &[(&str, &str)]) -> String {
        let mut result = self.lookup(locale, key).unwrap_or(key).to_owned();
        for (name, value) in values {
            result = result.replace(&format!("<{name}>"), value);
        }
        result
    }

    pub fn text(&self, locale: Option<&str>, key: &str, values: &[(&str, &str)]) -> Text {
        localized(self.lookup(locale, key), key, values)
    }
}

fn localized(template: Option<&str>, key: &str, values: &[(&str, &str)]) -> Text {
    let Some(template) = template else {
        return Text::Plain(key.into());
    };
    Text::Mini(Template {
        mini: template.into(),
        placeholders: values
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect(),
    })
}

impl Text {
    pub fn localized(entries: &Entries, key: &str, values: &[(&str, &str)]) -> Self {
        localized(entries.get(key).map(String::as_str), key, values)
    }
}

#[test]
fn locale_fallback_and_literal_values() {
    let catalog = Catalog::core(None).unwrap();
    assert_eq!(
        catalog.text(Some("en_gb"), "travel.connected", &[]),
        catalog.text(None, "travel.connected", &[])
    );
    let text = catalog.text(Some("es_ES"), "travel.connected", &[("server", "<red>")]);
    assert!(
        matches!(text,Text::Mini(t) if t.placeholders["server"]=="<red>" && t.mini.contains("Conectado"))
    );
}

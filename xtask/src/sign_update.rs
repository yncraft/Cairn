// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use nsh_package::{PublicKey, TrustStore};
use nsh_updater::{Asset, MANIFEST, Manifest, PackageAsset, SIGNATURE};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::{env, fs};
use xtask::package::SETUP_EXE_NAME;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(clap::Args)]
pub(crate) struct SignUpdate {
    #[arg(long, default_value = "dist")]
    directory: PathBuf,
    #[arg(long, default_value = "desktop")]
    desktop: PathBuf,
    #[command(subcommand)]
    operation: Operation,
}

#[derive(clap::Subcommand)]
enum Operation {
    /// Sign a new update manifest for the Windows installer
    Release,
    /// Verify the published installer and re-sign the manifest with updated notes
    Refresh,
    /// Verify a newer OTA package and sign the updated manifest
    Ota { build: u64 },
}

#[derive(serde::Deserialize)]
struct App {
    id: String,
    version: String,
    build: u64,
    updater: Updater,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Updater {
    github: String,
    public_key: String,
    packages: nsh_updater::Packages,
}

impl App {
    fn url(&self, file: &str) -> String {
        format!(
            "https://github.com/{}/releases/download/v{}/{file}",
            self.updater.github, self.version
        )
    }

    fn release(&self, directory: &Path) -> Result<Manifest> {
        let bytes = fs::read(directory.join(SETUP_EXE_NAME))?;
        let mut installer = Asset::default();
        installer.url = self.url(SETUP_EXE_NAME);
        installer.sha256 = Some(nsh_updater::sha256(&bytes));
        installer.size = Some(bytes.len() as u64);
        let mut manifest = Manifest::default();
        manifest.id.clone_from(&self.id);
        manifest.version.clone_from(&self.version);
        manifest
            .platforms
            .insert("windows-x86_64".into(), installer);
        Ok(manifest)
    }

    fn published(&self, directory: &Path) -> Result<Manifest> {
        let bytes = fs::read(directory.join(MANIFEST))?;
        let signature = fs::read(directory.join(SIGNATURE))?;
        nsh_updater::verify(&self.updater.public_key, &bytes, &signature)?;
        let mut manifest: Manifest = serde_json::from_slice(&bytes)?;
        if manifest.id != self.id || manifest.version != self.version {
            return Err("Published manifest does not match the shipped app".into());
        }
        let installer = manifest
            .platforms
            .get_mut("windows-x86_64")
            .ok_or("Missing Windows installer")?;
        let setup = fs::read(directory.join(SETUP_EXE_NAME))?;
        if installer.sha256.as_ref() != Some(&nsh_updater::sha256(&setup))
            || installer.size != Some(setup.len() as u64)
        {
            return Err("Installer does not match the signed release".into());
        }
        installer.url = self.url(SETUP_EXE_NAME);
        manifest.package = manifest.package.filter(|p| p.build > self.build);
        Ok(manifest)
    }

    fn package(&self, directory: &Path, build: u64) -> Result<PackageAsset> {
        let file = format!("{}-{build}.nshpkg", self.id);
        let bytes = fs::read(directory.join(&file))?;
        let mut trust = TrustStore::new();
        for root in &self.updater.packages.roots {
            trust.add_root(PublicKey::from_base64(root)?);
        }
        let package = trust.verify(&bytes, "")?;
        if package.app.id != self.id
            || package.app.version != self.version
            || package.app.build != build
        {
            return Err("OTA package does not match the requested app, version and build".into());
        }
        let mut asset = PackageAsset::default();
        asset.version = package.app.version;
        asset.build = build;
        asset.url = self.url(&file);
        asset.sha256 = nsh_updater::sha256(&bytes);
        asset.size = Some(bytes.len() as u64);
        asset.min_runtime = package
            .requirements
            .min_runtime
            .ok_or("Missing package runtime")?;
        asset.requires = package.requirements.requires;
        asset.parts = package.requirements.parts;
        Ok(asset)
    }
}

impl SignUpdate {
    pub(crate) fn run(self) -> Result<()> {
        self.sign(&env::var("NSH_UPDATE_KEY")?, env::var("RELEASE_NOTES").ok())
    }

    fn sign(self, key: &str, notes: Option<String>) -> Result<()> {
        let app: App = serde_json::from_slice(&fs::read(self.desktop.join("nsh.json"))?)?;
        let mut manifest = match self.operation {
            Operation::Release => app.release(&self.directory)?,
            Operation::Refresh | Operation::Ota { .. } => app.published(&self.directory)?,
        };
        if let Operation::Ota { build } = self.operation {
            let current = manifest.package.as_ref().map_or(app.build, |p| p.build);
            if build <= current {
                return Err(format!("OTA build {build} must exceed {current}").into());
            }
            manifest.package = Some(app.package(&self.directory, build)?);
        } else {
            manifest.notes = Some(
                notes
                    .filter(|s| !s.trim().is_empty())
                    .ok_or("Missing release notes")?,
            );
        }
        let bytes = serde_json::to_vec_pretty(&manifest)?;
        let signature = nsh_updater::sign(key.trim(), &bytes)?;
        nsh_updater::verify(&app.updater.public_key, &bytes, signature.as_bytes())?;
        fs::write(self.directory.join(MANIFEST), bytes)?;
        fs::write(self.directory.join(SIGNATURE), signature)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_update_uses_the_installer_and_cannot_refresh_changed_bytes() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let key = nsh_package::SecretKey::generate()?;
        let public = key.public().to_base64();
        let mut config = serde_json::json!({
            "id": "io.github.zyyyyynnn.cairn", "version": "1.1.0", "build": 2,
            "updater": {"github": "yncraft/Cairn", "publicKey": public, "packages": {"roots": [public]}}
        });
        fs::write(dir.join("nsh.json"), config.to_string())?;
        let installer = b"shipped installer";
        fs::write(dir.join(SETUP_EXE_NAME), installer)?;
        let sign = |operation| {
            SignUpdate {
                desktop: dir.to_owned(),
                directory: dir.to_owned(),
                operation,
            }
            .sign(&key.to_base64(), Some("Release notes".into()))
        };
        sign(Operation::Release)?;
        let bytes = fs::read(dir.join(MANIFEST))?;
        let sig = fs::read(dir.join(SIGNATURE))?;
        config["updater"]["id"] = config["id"].clone();
        config["updater"]["version"] = "1.0.0".into();
        let client = nsh_updater::Config::parse(&serde_json::to_vec(&config["updater"])?)?;
        let available = client.check(&bytes, Some(&sig), "windows-x86_64")?.unwrap();
        assert!(available.url.ends_with("/v1.1.0/CairnSetup.exe"));
        assert_eq!(available.sha256, Some(nsh_updater::sha256(installer)));
        assert!(
            serde_json::from_slice::<Manifest>(&bytes)?
                .package
                .is_none()
        );
        fs::write(dir.join(SETUP_EXE_NAME), "different installer")?;
        assert!(sign(Operation::Refresh).is_err());
        assert_eq!(fs::read(dir.join(MANIFEST))?, bytes);
        Ok(())
    }
}

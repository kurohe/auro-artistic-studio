//! An optional package's manifest: a small text file (format in
//! `docs/packages.md`) that says who made the package, its licence, and
//! each of its files with its size, its SHA-256 and where it comes from.
//! People can write and share one: a manifest that names its files by a
//! path instead of a link installs from the folder it is in, with no
//! network.

use semver::Version;

use crate::{ContentHash, PackageKind, PackageManifest, PkgError};

/// The name of the manifest inside an installed package's folder, and
/// the extension of a manifest file people share.
pub const MANIFEST: &str = "package.suepkg";
/// The manifest format this build writes and reads.
pub const FORMAT: u32 = 1;
/// One file of a package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageFile {
    /// Its name in the package's folder: a plain file name.
    pub name: String,
    /// Its size in bytes.
    pub size: u64,
    /// Its SHA-256.
    pub hash: ContentHash,
    /// Where it comes from: an `https://` link, or a path relative to
    /// the manifest's own folder.
    pub source: String,
}

impl PackageFile {
    /// `true` when the file is fetched from the network.
    #[must_use]
    pub fn remote(&self) -> bool {
        self.source.starts_with("https://") || self.source.starts_with("http://")
    }
}

/// An optional package, as its manifest describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionalPackage {
    /// Its id: `[a-z0-9][a-z0-9._-]*`, also its folder's name.
    pub id: String,
    /// What people read.
    pub name: String,
    /// Its version.
    pub version: Version,
    /// What it installs.
    pub kind: PackageKind,
    /// What it is for, in a sentence.
    pub summary: String,
    /// Its licence, as an SPDX expression (`Apache-2.0`).
    pub licence: String,
    /// Who made what is in it.
    pub author: String,
    /// Where it comes from: the project's page.
    pub homepage: String,
    /// Its files.
    pub files: Vec<PackageFile>,
}

fn kind_named(name: &str) -> Option<PackageKind> {
    [
        PackageKind::Applet,
        PackageKind::Codec,
        PackageKind::AiModel,
        PackageKind::RiceTheme,
        PackageKind::CoreUpdate,
    ]
    .into_iter()
    .find(|kind| kind.name() == name)
}

pub(crate) fn valid_id(id: &str) -> bool {
    let mut bytes = id.bytes();
    let first = bytes
        .next()
        .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    first
        && id.len() <= 128
        && bytes.all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
        })
}

/// A plain file name: no folders, no drive, nothing hidden.
fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains(['/', '\\', ':'])
        && name != MANIFEST
        && !name.ends_with(".part")
}

impl OptionalPackage {
    /// The package a manifest's `text` describes.
    ///
    /// A manifest is lines of `key = value`; lines that are empty or
    /// start with `#` are passed over. A `file` line is
    /// `name | size | sha256 | source`, one per file. Keys this build
    /// does not know are passed over, so newer manifests still load.
    ///
    /// # Errors
    ///
    /// [`PkgError::Manifest`] saying which line is wrong or what is
    /// missing, [`PkgError::InvalidId`], [`PkgError::InvalidVersion`] and
    /// [`PkgError::InvalidHex`] for those values.
    pub fn parse(text: &str) -> Result<Self, PkgError> {
        let bad = |what: String| PkgError::Manifest(what);
        let mut format = None;
        let mut id = None;
        let mut name = None;
        let mut version = None;
        let mut kind = PackageKind::AiModel;
        let (mut summary, mut licence, mut author, mut homepage) =
            (String::new(), String::new(), String::new(), String::new());
        let mut files: Vec<PackageFile> = Vec::new();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(bad(format!("line {} is not `key = value`", number + 1)));
            };
            let (key, value) = (key.trim(), value.trim());
            match key {
                "format" => {
                    format = Some(value.parse::<u32>().map_err(|_| {
                        bad(format!("line {}: the format is not a number", number + 1))
                    })?);
                }
                "id" => id = Some(value.to_owned()),
                "name" => name = Some(value.to_owned()),
                "version" => {
                    version = Some(
                        Version::parse(value)
                            .map_err(|_| PkgError::InvalidVersion(value.to_owned()))?,
                    );
                }
                "kind" => {
                    kind = kind_named(value).ok_or_else(|| {
                        bad(format!(
                            "line {}: `{value}` is no kind of package",
                            number + 1
                        ))
                    })?;
                }
                "summary" => summary = value.to_owned(),
                "licence" | "license" => licence = value.to_owned(),
                "author" => author = value.to_owned(),
                "homepage" => homepage = value.to_owned(),
                "file" => {
                    let parts: Vec<&str> = value.split('|').map(str::trim).collect();
                    let [file, size, hash, source] = parts.as_slice() else {
                        return Err(bad(format!(
                            "line {}: a file is `name | size | sha256 | source`",
                            number + 1
                        )));
                    };
                    if !plain_name(file) || files.iter().any(|found| found.name == *file) {
                        return Err(bad(format!(
                            "line {}: `{file}` is not a plain file name of its own",
                            number + 1
                        )));
                    }
                    let size = size.parse::<u64>().map_err(|_| {
                        bad(format!(
                            "line {}: the size is not a number of bytes",
                            number + 1
                        ))
                    })?;
                    if source.is_empty() {
                        return Err(bad(format!("line {}: the file has no source", number + 1)));
                    }
                    files.push(PackageFile {
                        name: (*file).to_owned(),
                        size,
                        hash: ContentHash::from_hex(hash)?,
                        source: (*source).to_owned(),
                    });
                }
                _ => {}
            }
        }
        match format {
            Some(FORMAT) => {}
            Some(other) => {
                return Err(bad(format!(
                    "the manifest is format {other}; this Auro Artistic Studio reads format {FORMAT}"
                )));
            }
            None => return Err(bad("the manifest has no `format`".to_owned())),
        }
        let id = id.ok_or_else(|| bad("the manifest has no `id`".to_owned()))?;
        if !valid_id(&id) {
            return Err(PkgError::InvalidId(id));
        }
        if files.is_empty() {
            return Err(bad("the manifest lists no `file`".to_owned()));
        }
        Ok(Self {
            name: name
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| id.clone()),
            id,
            version: version.ok_or_else(|| bad("the manifest has no `version`".to_owned()))?,
            kind,
            summary,
            licence,
            author,
            homepage,
            files,
        })
    }

    /// The manifest's text, which [`Self::parse`] reads back.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut out = format!(
            "format = {FORMAT}\nid = {}\nname = {}\nversion = {}\nkind = {}\n",
            self.id, self.name, self.version, self.kind
        );
        for (key, value) in [
            ("summary", &self.summary),
            ("licence", &self.licence),
            ("author", &self.author),
            ("homepage", &self.homepage),
        ] {
            if !value.is_empty() {
                out.push_str(&format!("{key} = {value}\n"));
            }
        }
        for file in &self.files {
            out.push_str(&format!(
                "file = {} | {} | {} | {}\n",
                file.name,
                file.size,
                file.hash.to_hex(),
                file.source
            ));
        }
        out
    }

    /// The bytes of all its files.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    /// `true` when any of its files comes from the network.
    #[must_use]
    pub fn remote(&self) -> bool {
        self.files.iter().any(PackageFile::remote)
    }

    /// The package as the resolver and the updater know packages: its
    /// payload is the hash of its files' hashes, in order.
    ///
    /// # Errors
    ///
    /// As [`PackageManifest::new`].
    pub fn manifest(&self) -> Result<PackageManifest, PkgError> {
        let mut all = Vec::with_capacity(self.files.len() * 32);
        for file in &self.files {
            all.extend_from_slice(file.hash.to_hex().as_bytes());
        }
        let mut manifest =
            PackageManifest::new(&self.id, &self.version.to_string(), self.kind, &all)?
                .with_summary(self.summary.clone());
        manifest.payload_size = self.size();
        Ok(manifest)
    }
}
